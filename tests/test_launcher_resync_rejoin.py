"""The restarting resync's next round, replayed (resync-1, 11 Dec 2026; live-27 run L3a of the 0.26.5.5 candidate): the
host pressed Resync, every X4 closed, the host continued the desync save as a new master game, and BOTH joiners never
came back: their rejoin by the host's address (a direct-mode game) reached the ENDED game's lobby, which hostreports
keeps open for the players' records (Inbox.linger); it refused them with "the game is over" and the ended game's code;
they looked that code up at the master, which had given the continued game a new code (a direct game's host told only
its own relay, so the old code was not kept), and waited there until their time ran out; the host, which had heard
nothing of them in its new game, started alone after rejoin.START_AFTER_S.

Real sockets on this PC (the host's lobbies on loopback), fakes of the master (tests/netplay_fakes.py); no X4 runs."""
import hashlib
import json
import os
import socket
import sys
import tempfile
import threading
import time
import types
import unittest
from pathlib import Path
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'src'))
sys.path.insert(0, str(Path(__file__).resolve().parent))
from lockstep.launcher import hostreports, netjoin, netlan, netlobby, netplay, nethost, rejoin, savedgames  # noqa: E402
import netplay_fakes as fakes  # noqa: E402
import test_launcher_netplay as flows  # noqa: E402

OLD_ID, NEW_ID = '23f1ea676223d218', '5a6dcd144dac5a45'
OLD_CODE, NEW_CODE = 'XCK7-GQLF', 'K7QX-3FNA'


class Lobby:
    """A host's TCP lobby (netlan.GameHost) polled on its own thread, as nethost's wait loop or Inbox.linger polls it."""

    def __init__(self, port, release, kit, folder, game_id, code, log):
        self.host = netlan.GameHost(port, 3, release, kit, netlan.AllowList(Path(folder) / 'allow.txt'), log)
        self.host.game_id, self.host.code = game_id, code
        self.stop = threading.Event()
        self.thread = threading.Thread(target=self.run, daemon=True)
        self.thread.start()

    def run(self):
        while not self.stop.is_set():
            self.host.poll()
            self.stop.wait(0.05)

    def close(self):
        self.stop.set()
        self.thread.join(2)
        self.host.close()


class JoinerThroughTheEndedLobby(flows.FlowCase):
    """A joiner of the round after the restart (direct mode: JOINCODE|<host address>, rejoin.join_text) meets the
    ended game's lobby first, then the continued game's."""

    def setUp(self):
        super().setUp()
        hostreports.KNOCKS.clear()
        self.host_logs = []
        self.inbox = hostreports.Inbox(self.root / 'host', log=self.host_logs.append)
        self.lobbies = []

    def tearDown(self):
        hostreports.stop_lingers()
        self.inbox.stop_linger()
        for lobby_ in self.lobbies:
            lobby_.close()
        hostreports.KNOCKS.clear()
        super().tearDown()

    def test_a_server_behind_the_relay_answers_its_own_pc_alone(self):
        files, server, relay = self.session_files(3), {'X4LS_SERVER_SLOT': '1'}, {netplay.RELAY_ONLY_ENV: '1'}
        for number, (environ, address) in enumerate((({}, '0.0.0.0'), (server, '0.0.0.0'), (relay, '0.0.0.0'),
                                                     ({**server, **relay}, '127.0.0.1'))):
            flow = self.flow(f'host{number}', fakes.network(fakes.FakeMaster()), host_files=files)
            with mock.patch.dict(os.environ, environ):
                lobby_ = nethost.HostJob(flow, netplay.parse_request('HOST|0|3|G')).open_lobby(files, False)
            self.assertEqual(lobby_.server.getsockname()[0], address, environ)
            lobby_.close()

    def test_l3b1_round_two_is_a_new_flow_and_its_lobby_gets_the_port_and_the_knocks(self):
        """live-27 L3b1 (11 Dec, the published 0.26.5.5): the round after the restart is a NEW Flow with a NEW Inbox
        (netlobby.run_once), as here. Its open_lobby stopped only its own Inbox's linger (none); the round before's lobby
        kept listening beside the new one on the same port and answered every joiner 'the game is over' for good, and
        its knocks were not in the new round's Inbox: the host started alone. (The replay above stopped the linger on
        the same Inbox by hand: what the real round never did.)"""
        files = self.session_files(3)
        round1 = self.flow('host1', fakes.network(fakes.FakeMaster()), host_files=files)
        round1.start_host_reports(self.root / 'host1' / 'local')
        old = nethost.HostJob(round1, netplay.parse_request('HOST|0|3|G')).open_lobby(files, False)
        old.game_id, old.code = OLD_ID, OLD_CODE
        round1.session_started.set()
        round1.host_lobby_over(old)                       # the round's job ended: its lobby lingers (hostreports)
        job, request = self.joiner('b', 2)
        rounds, tries = [], []

        def next_round(seconds):
            tries.append(1)
            if len(tries) > 6:
                raise AssertionError('the joiner still reaches the ended game\'s lobby')
            if not rounds:   # the host's next round: a new Flow (netlobby.run_once), the same port
                round2 = self.flow('host2', fakes.network(fakes.FakeMaster()), host_files=files)
                round2.start_host_reports(self.root / 'host2' / 'local')
                job2 = nethost.HostJob(round2, netplay.parse_request('HOST|0|3|G'))
                new = job2.open_lobby(files, False)
                new.game_id, new.code = NEW_ID, NEW_CODE
                self.lobbies.append(types.SimpleNamespace(close=lambda: None))
                poller = Lobby.__new__(Lobby)
                poller.host, poller.stop = new, threading.Event()
                poller.thread = threading.Thread(target=poller.run, daemon=True)
                poller.thread.start()
                self.lobbies.append(poller)
                rounds.append(round2)
        job.sleep = next_round
        job.join_lan(netplay.join_target(request.text, fakes.normalize_code))
        self.assertEqual(job.codes, [NEW_CODE], job.flow.logs)
        self.assertEqual(len(tries), 1, job.flow.logs)    # one 'not open yet', then the new lobby
        self.assertTrue(any('the last game\'s lobby closed (1)' in line for line in rounds[0].logs), rounds[0].logs)
        self.assertEqual(rounds[0].host_inbox.knocked({rejoin.slot_key(2)}, rejoin.START_HOLD_MAX_S),
                         {rejoin.slot_key(2)})            # the round before's knock reaches the new round's host

    def ended_lobby(self, kit):
        """The round before's lobby, after its game: taking records only (what nethost's on_end hands to the inbox)."""
        old = netlan.GameHost(self.port, 3, self.RELEASE, kit, netlan.AllowList(self.root / 'old' / 'allow.txt'),
                              self.host_logs.append)
        old.game_id, old.code, old.inbox = OLD_ID, OLD_CODE, self.inbox
        self.inbox.linger(old, seconds=60)
        return old

    def joiner(self, name, slot, chat=''):
        flow = self.flow(name, fakes.network(fakes.FakeMaster()))
        flow.backend.chat_name = lambda: chat
        flow.config.rejoin = {'role': 'join', 'mode': 'direct', 'slot': slot, 'code': OLD_CODE, 'game_id': OLD_ID,
                              'address': '127.0.0.1', 'tcp_port': self.port}
        request = netplay.parse_request(rejoin.join_text(flow.config.rejoin, {}))
        job = netjoin.JoinJob(flow, request)
        job.codes, job.shown = [], []
        job.join_master = lambda code=None, game_id=None, listed=None, hint=(): job.codes.append(code)
        job.show = lambda phase, *lines, **fields: job.shown.append(lines[0] if lines else '')
        return job, request

    def test_the_ended_lobby_says_over_without_its_code_and_keeps_the_knock(self):
        kit = 'k' * 12
        self.ended_lobby(kit)
        with socket.create_connection(('127.0.0.1', self.port), timeout=5) as sock:
            _lines, answer = netlan.ask(sock, {'join': 1, 'release': self.RELEASE, 'kit': kit, 'token': None,
                                               'name_key': rejoin.slot_key(2)}, 5)
        self.assertEqual(answer, {'ok': False, 'why': 'the game is over', 'over': True})   # no 'code': never the old one
        self.assertEqual(self.inbox.knocked({rejoin.slot_key(2), rejoin.slot_key(3)}, 300), {rejoin.slot_key(2)})
        self.assertEqual(self.inbox.knocked({rejoin.slot_key(2)}, 300, now=time.monotonic() + 301), set())

    def test_l3a_both_joiners_end_in_the_continued_game(self):
        """L3a, 22:33:54: both joiners asked the ended lobby; now each asks again until the continued game's lobby answers
        with ITS code (the old code is never looked up), and the host's inbox knows both are on their way back."""
        jobs = [self.joiner('b', 2), self.joiner('c', 3, chat='Cy')]
        self.ended_lobby(jobs[0][0].config.kit.kit_id)
        opened, asked, lock = threading.Event(), [], threading.Lock()

        def next_round(seconds):
            """Both joiners were refused by the ended lobby (as at 22:33:54); then the host's next round opens its lobby
            (nethost.open_lobby: stop_linger first, the same port)."""
            with lock:
                asked.append(1)
                if len(asked) == 2 and not opened.is_set():
                    self.inbox.stop_linger()
                    self.lobbies.append(Lobby(self.port, self.RELEASE, jobs[0][0].config.kit.kit_id, self.root / 'new',
                                              NEW_ID, NEW_CODE, self.host_logs.append))
                    opened.set()
            opened.wait(10)
        errors = []

        def run(job, request):
            try:
                job.join_lan(netplay.join_target(request.text, fakes.normalize_code))
            except Exception as error:   # noqa: BLE001 - reported by the test
                errors.append(error)
        threads = []
        for job, request in jobs:
            self.assertEqual(request.text, f'127.0.0.1:{self.port}')          # direct: the host's address, not a code
            job.sleep = next_round
            threads.append(threading.Thread(target=run, args=(job, request), daemon=True))
        for thread in threads:
            thread.start()
        for thread in threads:
            thread.join(20)
        self.assertEqual(errors, [])
        for job, _request in jobs:
            self.assertEqual(job.codes, [NEW_CODE], (job.flow.logs, self.host_logs))  # the continued game's code only
            self.assertTrue(any('the continued game is not open yet (The host\'s game is over.' in line
                                for line in job.flow.logs), job.flow.logs)
        self.assertEqual(sum('refused 127.0.0.1: the game is over' in line for line in self.host_logs), 2)
        self.assertEqual(sum('refused 127.0.0.1: this game is joined with its code' in line for line in self.host_logs), 2)
        knocked = self.inbox.knocked({rejoin.slot_key(2), savedgames.name_key('Cy')}, rejoin.START_HOLD_MAX_S)
        self.assertEqual(knocked, {rejoin.slot_key(2), savedgames.name_key('Cy')})   # both on their way back

    def test_a_join_that_failed_and_came_in_again_speaks_with_its_new_ticket_only(self):
        """27 Dec, a real game: the friend's line was gone for 30 s in his download behind the Resync. He came in by himself,
        and the join before went on beating and telling its steps with its old ticket, refused every 2 s all game long."""
        master = fakes.FakeMaster()
        host = self.flow('host', fakes.network(master, fakes.FakeNat(reachable=True)), host_files=self.session_files(2))
        host.request('HOST|0|2|')
        self.wait_phase(host, 'hosting')
        joiner = self.flow('b', fakes.network(master))
        joiner.config.rejoin = {'role': 'join', 'mode': 'direct', 'slot': 2, 'code': OLD_CODE, 'game_id': OLD_ID,
                                'address': '127.0.0.1', 'tcp_port': self.port}
        real, failed = netjoin.JoinJob.master_session, []

        def session(job, *args):
            if not failed:
                failed.append(1)
                raise netplay.JobFailed('The download of session-save.xml.gz from the master server failed: timed out')
            return real(job, *args)
        with mock.patch.object(netjoin.JoinJob, 'master_session', session), mock.patch.object(netjoin, 'JOIN_BEAT_S', 0.05):
            joiner.request(rejoin.join_text(joiner.config.rejoin, {}))
            start = joiner.take_start(timeout=20)
        self.assertIsNotNone(start, (joiner.state.lines, joiner.logs[-6:]))
        self.assertEqual(len(master.called('join')), 2, joiner.logs)
        game = next(iter(master.games.values()))
        said = len(master.calls)
        time.sleep(1)
        with master.lock:
            later = [(name, args[1]) for name, args, _ in master.calls[said:] if name in ('heartbeat', 'step')]
        self.assertEqual([name for name, ticket in later if ticket not in (*game['tickets'], game['secret'])], [])

    def test_the_rejoin_asks_the_ended_lobby_every_second(self):
        """resync-time-2 (17 Dec): the joiner of a resync in place asks for the continued game every RESYNC_EVERY_S (1 s)
        in the first RESYNC_FAST_S, as the master's look_up does, not every HOST_OPEN_EVERY_S (5 s): at 5 s it sat up to
        5 s past the host's open (RTON: prepared 01:53:48, asked :50, then :55)."""
        job, request = self.joiner('b', 2)
        self.ended_lobby(job.config.kit.kit_id)
        waits = []

        def next_round(seconds):
            waits.append(seconds)
            if len(waits) == 2:   # refused twice by the ended lobby, then the host's next round opens its lobby
                self.inbox.stop_linger()
                self.lobbies.append(Lobby(self.port, self.RELEASE, job.config.kit.kit_id, self.root / 'new', NEW_ID,
                                          NEW_CODE, self.host_logs.append))
        job.sleep = next_round
        job.join_lan(netplay.join_target(request.text, fakes.normalize_code))
        self.assertEqual(job.codes, [NEW_CODE])
        self.assertEqual(waits, [netjoin.RESYNC_EVERY_S] * 2)
        self.assertLess(netjoin.RESYNC_EVERY_S, netjoin.HOST_OPEN_EVERY_S)

    def test_two_hosts_never_share_a_port(self):
        """25 Dec, 0292j-2-05: two hosts on one PC had their lobbies on one port, Windows gave the calls of a player
        behind a Resync to the other game's. A second lobby is refused now, and its host is told which port."""
        files = self.session_files(2)
        first = Lobby(self.port, self.RELEASE, 'k' * 12, self.root / 'one', OLD_ID, OLD_CODE, self.host_logs.append)
        self.lobbies.append(first)
        with self.assertRaises(OSError):
            netlan.GameHost(self.port, 2, self.RELEASE, 'k' * 12, netlan.AllowList(self.root / 'two' / 'allow.txt'))
        flow = self.flow('host1', fakes.network(fakes.FakeMaster()), host_files=files)
        job = nethost.HostJob(flow, netplay.parse_request('HOST|0|2|G'))
        with mock.patch.object(nethost, 'PORT_WAIT_S', 0), self.assertRaises(netplay.JobFailed) as got:
            job.open_lobby(files, False)
        self.assertIn(f'TCP port {self.port} is taken', got.exception.lines[0])
        with mock.patch.object(job, 'show') as page, mock.patch.object(job, 'sleep', lambda seconds: first.close()):
            new = job.open_lobby(files, False)   # given free while it waits, and the page says what it waits for
        self.addCleanup(new.close)
        self.assertIn(f'Waiting for TCP port {self.port}', page.call_args.args[1])
        new.close()
        flow.logs[:] = []
        new = job.open_lobby(files, False)   # free at once
        self.addCleanup(new.close)
        self.assertFalse([line for line in flow.logs if 'still taken' in line], flow.logs)

    def test_a_resync_waits_for_the_ended_rounds_lobby(self):
        """The ended round's job is still on its way out, its lobby open and not yet with the records: the next round's
        host waits for it instead of listening beside it."""
        files = self.session_files(3)
        round1 = self.flow('host1', fakes.network(fakes.FakeMaster()), host_files=files)
        round1.start_host_reports(self.root / 'host1' / 'local')
        old = nethost.HostJob(round1, netplay.parse_request('HOST|0|3|G')).open_lobby(files, False)
        old.game_id, old.code = OLD_ID, OLD_CODE
        round1.session_started.set()
        round2 = self.flow('host2', fakes.network(fakes.FakeMaster()), host_files=files)
        round2.config.rejoin = {'role': 'host', 'mode': 'direct', 'slot': 1, 'game_id': OLD_ID}
        ends = threading.Timer(0.7, round1.host_lobby_over, (old,))
        ends.start()
        self.addCleanup(ends.join)
        new = nethost.HostJob(round2, netplay.parse_request('HOST|0|3|G')).open_lobby(files, False)
        self.addCleanup(new.close)
        said = [line for line in round2.logs if 'still taken' in line or 'closed now' in line]
        self.assertEqual(len(said), 2, round2.logs)
        with socket.create_connection(('127.0.0.1', self.port), timeout=5) as sock:
            new.game_id, new.code = NEW_ID, NEW_CODE
            netlan.lobby.send(sock, {'join': 1, 'release': self.RELEASE})
            end = time.monotonic() + 5
            while time.monotonic() < end and not any('its code' in line for line in round2.logs):
                new.poll()
                time.sleep(0.02)
            self.assertEqual(netlan.lobby.Lines(sock).poll()[0]['code'], NEW_CODE)   # the new round's lobby has the port

    def server(self, *codes):
        """A server that knows these games' codes only."""
        def code(text):
            if text in codes:
                return {'game_id': NEW_ID}
            raise fakes.MasterError('unknown', 'no game has this code', 404)
        return types.SimpleNamespace(code=code)

    def test_another_games_code_is_not_waited_for(self):
        """The other game's host gave its own code, which this player's server does not know: said once, and after
        HOST_CODE_WAIT_S the host's address is asked again. The player waited in silence for good before."""
        kit = 'k' * 12
        other = Lobby(self.port, self.RELEASE, kit, self.root / 'other', 'aa' * 8, 'QQQQ-3FNA', self.host_logs.append)
        self.lobbies.append(other)
        job, request = self.joiner('b', 2)
        server = self.server(NEW_CODE)

        def join_master(code=None, game_id=None, listed=None, hint=()):
            job.codes.append(code)
            job.found = job.look_up(server, code, game_id, listed)

        def sleep(_seconds):
            if 'not open yet' in job.flow.logs[-1] and other in self.lobbies:   # the other game ends: this player's host has its port
                self.lobbies.remove(other)
                other.close()
                self.lobbies.append(Lobby(self.port, self.RELEASE, kit, self.root / 'new', NEW_ID, NEW_CODE, self.host_logs.append))
        job.join_master, job.sleep = join_master, sleep
        with mock.patch.object(netjoin, 'HOST_CODE_WAIT_S', 0):
            job.join_lan(netplay.join_target(request.text, fakes.normalize_code))
        self.assertEqual((job.codes, job.found), (['QQQQ-3FNA', NEW_CODE], {'game_id': NEW_ID}))
        self.assertEqual(sum('not at the server yet (no game has this code)' in line for line in job.flow.logs), 1, job.flow.logs)

    def test_the_players_own_code_is_waited_for_as_before(self):
        """A code this player was given (its game is still being made): no matter how long, but the log says why."""
        job, _request = self.joiner('b', 2)
        asks = []

        def sleep(_seconds):
            asks.append(1)
            if len(asks) == 5:
                raise netplay.Cancelled()
        job.sleep = sleep
        with mock.patch.object(netjoin, 'HOST_CODE_WAIT_S', 0), self.assertRaises(netplay.Cancelled):
            job.look_up(self.server(), NEW_CODE, None, None)
        self.assertEqual(sum('not at the server yet' in line for line in job.flow.logs), 1, job.flow.logs)

    def test_a_joiner_that_is_not_rejoining_is_told_the_game_is_over(self):
        job, request = self.joiner('b', 2)
        job.flow.config.rejoin = None
        self.ended_lobby(job.config.kit.kit_id)
        with self.assertRaises(netplay.JobFailed) as failed:
            job.join_lan(netplay.join_target(request.text, fakes.normalize_code))
        self.assertEqual(failed.exception.lines[0], 'The host\'s game is over.')
        self.assertEqual(job.codes, [])

    def test_the_old_code_is_never_joined_even_while_the_wait_is_over(self):
        """Past rejoin.REJOIN_WAIT_S the ended lobby's answer ends the join with its line, not with the old code."""
        job, request = self.joiner('b', 2)
        job.flow.config.rejoin['began'] = time.monotonic() - rejoin.REJOIN_WAIT_S - 1
        self.ended_lobby(job.config.kit.kit_id)
        with self.assertRaises(netplay.JobFailed):
            job.join_lan(netplay.join_target(request.text, fakes.normalize_code))
        self.assertEqual(job.codes, [])


class TheServerIsGoneBehindAResync(flows.FlowCase):
    """A private server game whose relay is the host's PC; at the Resync the lobby server does not answer any more. The
    host's next round opens on the LAN, the friend comes by the host's address: they play on together."""

    def setUp(self):
        super().setUp()
        self.gone = fakes.FakeMaster(reachable=False)
        self.host = self.flow('host', fakes.network(self.gone), host_files=self.session_files(2))
        self.host.config.rejoin = {'role': 'host', 'mode': 'direct', 'slot': 1, 'code': OLD_CODE, 'game_id': OLD_ID,
                                   'secret': 'ab' * 16, 'players': 2, 'token': 'cd' * 16}

    def friend(self, **changed):
        flow = self.flow('friend', fakes.network(self.gone))
        flow.config.rejoin = {'role': 'join', 'mode': 'direct', 'slot': 2, 'code': OLD_CODE, 'game_id': OLD_ID,
                              'address': '127.0.0.1', 'tcp_port': self.port, 'token': 'cd' * 16, **changed}
        flow.request(rejoin.join_text(flow.config.rejoin, {}))
        return flow

    def test_the_players_of_the_ended_round_come_in_and_play_on(self):
        self.host.request('HOST|0|2|')
        self.wait_phase(self.host, 'hosting')
        friend = self.friend()
        starts = [flow.take_start(timeout=20) for flow in (friend, self.host)]
        self.assertTrue(all(starts), (friend.logs[-4:], self.host.logs[-4:]))
        self.assertEqual([(s.slot, s.mode, s.token) for s in starts], [(2, 'lan', 'cd' * 16), (1, 'lan', 'cd' * 16)])

    def test_a_friend_who_came_while_the_host_still_asked_for_the_server_gets_in(self):
        """27 Dec, a real game: his unanswered tries stayed open, the first of them took his place when the host opened, and he
        was refused: 'the game is full'."""
        for what in (mock.patch.dict(os.environ, {'X4MP_LOBBY_FIRST': '0'}), mock.patch.object(netjoin, 'ANSWER_WAIT_S', 0.5),
                     mock.patch.object(nethost, 'SERVER_SILENT_S', 0), mock.patch.object(netplay, 'MASTER_ASK_GAP_S', 2)):
            what.start()
            self.addCleanup(what.stop)
        self.host.request('HOST|0|2|')
        self.assertTrue(fakes.wait_for(lambda: any('asking again (2 of 3)' in line for line in self.host.logs)), self.host.logs)
        friend = self.friend()
        starts = [flow.take_start(timeout=20) for flow in (friend, self.host)]
        self.assertTrue(any('The host did not answer' in line for line in friend.logs), friend.logs)
        self.assertTrue(all(starts), (friend.logs[-4:], self.host.logs[-6:]))
        self.assertFalse([line for line in self.host.logs if 'the game is full' in line])
        self.assertEqual(sum('joined from' in line for line in self.host.logs), 1, self.host.logs)

    def test_both_keep_the_token_of_a_game_on_the_hosts_own_relay(self):
        kept = []
        for mode in ('direct', 'relay'):
            start = types.SimpleNamespace(mode=mode, slot=2, clients=2, token='cd' * 16, port=47000, relay_host='10.0.0.1', relay=None)
            for job in (nethost.HostJob(self.host, None), netjoin.JoinJob(self.host, None)):
                kept.append(job.rejoin_info(start, {'game_id': OLD_ID})['token'])
        self.assertEqual(kept, ['cd' * 16] * 2 + [''] * 2)

    def test_the_game_made_ahead_came_to_nothing_and_the_server_is_gone(self):
        """It was not asked while that game was on its way; the round ended with an error then."""
        self.gone.reachable = True
        ahead = mock.Mock(game={}, cancelled=threading.Event(), done=threading.Event(), ok=False, snapshot_key='another')

        def take(*_a, **_k):
            nethost._PRE_UPLOAD[0], self.gone.reachable = None, False
        for what in (mock.patch.dict(os.environ, {'X4MP_LOBBY_FIRST': '0'}), mock.patch.object(nethost, '_PRE_UPLOAD', [ahead]),
                     mock.patch.object(nethost, 'take_pre_upload', take), mock.patch.object(nethost, 'SERVER_SILENT_S', 0),
                     mock.patch.object(netplay, 'MASTER_ASK_GAP_S', 0)):
            what.start()
            self.addCleanup(what.stop)
        self.host.request('HOST|0|2|')
        self.wait_phase(self.host, 'hosting', 20)
        self.assertEqual(self.fields(self.host)['network']['mode'], 'lan')
        self.assertIsNotNone(self.friend().take_start(timeout=20), self.host.logs[-4:])

    def test_nobody_else_comes_in(self):
        self.host.request('HOST|0|2|')
        self.wait_phase(self.host, 'hosting')
        friend = self.friend(token='ef' * 16)
        self.assertTrue(fakes.wait_for(lambda: any('the invite code is not this game' in line for line in self.host.logs)), self.host.logs)
        self.assertIsNone(friend.take_start(timeout=1))

    def test_a_refusal_that_stays_ends_the_join_with_its_reason(self):
        """26 Dec: refused 80 times, once a second, and the page said nothing but 'waiting for the host'."""
        self.host.request('HOST|0|2|')
        self.wait_phase(self.host, 'hosting')
        with mock.patch.object(netjoin, 'REFUSED_S', 3):
            friend = self.friend(token='ef' * 16)
            self.wait_phase(friend, 'error', 20)
        self.assertEqual(friend.state.lines[:2], ('The host\'s game does not let this PC back in:', 'the invite code is not this game\'s'))
        self.assertEqual(sum('not open yet' in line for line in friend.logs), 1, friend.logs)

    def test_a_player_who_knows_only_the_code_waits_for_the_server_too(self):
        """The server's relay: his join ended with an error while the host was still asking for the server."""
        friend = self.flow('friend', fakes.network(self.gone))
        friend.config.rejoin = {'role': 'join', 'mode': 'relay', 'slot': 2, 'code': OLD_CODE, 'game_id': OLD_ID}
        with mock.patch.object(netjoin, 'HOST_OPEN_EVERY_S', 0.1), mock.patch.object(netplay, 'MASTER_ASK_GAP_S', 0.1):
            friend.request(rejoin.join_text(friend.config.rejoin, {}))
            self.assertTrue(fakes.wait_for(lambda: len(self.gone.called('health')) >= 7 or friend.state.phase == 'error'), friend.logs)
            self.assertEqual(friend.state.phase, 'joining', friend.state.lines)
            self.gone.reachable = True
            self.assertTrue(fakes.wait_for(lambda: self.gone.called('code')), friend.logs)


class HostWaitsForPlayersOnTheirWay(unittest.TestCase):
    """The continued game's host (x4ls host --start-after rejoin.START_AFTER_S) waits for a player that knocked at the
    ended game's lobby (on its way back) at most rejoin.START_HOLD_MAX_S and names it; a player nobody heard from is
    left out after START_AFTER_S."""

    def tearDown(self):
        hostreports.KNOCKS.clear()

    def job(self, knocks):
        logs = []
        hostreports.KNOCKS.clear()   # this process's knocks (every lobby round's Inbox shares them)
        inbox = hostreports.Inbox(None, log=logs.append)
        for key in knocks:
            inbox.knock(key)
        keys = {'2': rejoin.slot_key(2), '3': savedgames.name_key('Cy')}
        job = types.SimpleNamespace(config=types.SimpleNamespace(start_after=90, rejoin={'role': 'host'}),
                                    saved={'names': {'3': 'Cy'}}, flow=types.SimpleNamespace(log=logs.append, host_inbox=inbox),
                                    slot_keys=lambda: keys)
        return job, logs

    def due(self, job, game, at, present=(1,), away=(), **more):
        with mock.patch('time.time', return_value=1000.0 + at):
            return nethost.HostJob.start_after_due(job, game, away, present, **more)

    def test_the_host_never_begins_alone_while_a_player_is_refused(self):
        """A friend was refused 80 times in 90 s, then the host began without them."""
        with tempfile.TemporaryDirectory() as folder:
            lobby_ = Lobby(0, 'r', 'k' * 12, folder, None, '', lambda _line: None)
            try:
                lobby_.host.slot_keys = {2: 'theirs', 3: 'another'}
                port = lobby_.host.server.getsockname()[1]
                with socket.create_connection(('127.0.0.1', port), timeout=5) as sock:
                    _lines, answer = netlan.ask(sock, {'join': 1, 'release': 'r', 'kit': 'k' * 12, 'token': None, 'name_key': 'theirs'}, 5)
                knocking = lobby_.host.knocking()
                self.assertEqual((answer['ok'], knocking), (False, {2: 'the invite code is not this game\'s'}))
                with mock.patch.object(netlan, 'KNOCK_S', 0):
                    self.assertEqual(lobby_.host.knocking(), {})
            finally:
                lobby_.close()
        job, _logs = self.job([])
        game = {'hosting_since': 1000.0}
        self.assertFalse(self.due(job, game, 91, knocking=knocking))
        self.assertFalse(self.due(job, game, rejoin.START_HOLD_MAX_S + 60, knocking=knocking))   # as long as they ask
        self.assertTrue(self.due(job, game, rejoin.START_HOLD_MAX_S + 60))
        shown = []
        page = types.SimpleNamespace(config=job.config, saved=job.saved, own_slot=lambda: 1, parked_before=frozenset,
                                     flow=types.SimpleNamespace(state=types.SimpleNamespace(stick=lambda **k: shown.append(k['resync']['text']))))
        nethost.HostJob.rejoin_waiting(page, {1}, 3, {3: 'the game is full'})
        self.assertIn('Cy asks to come in and is refused: the game is full.', shown[0])

    def test_both_knocked_are_waited_for_and_named(self):
        job, logs = self.job([rejoin.slot_key(2), savedgames.name_key('Cy')])
        game = {'hosting_since': 1000.0}
        self.assertFalse(self.due(job, game, 91))
        self.assertEqual([line for line in logs if 'waits for player(s)' in line],
                         [f'netplay: the continued game waits for player(s) 2, 3: their launcher said it is on its way '
                          f'back (at most {rejoin.START_HOLD_MAX_S} s after hosting)'])
        self.assertFalse(self.due(job, game, 200, present=(1, 2)))          # player 2 joined: 3 is still awaited
        self.assertEqual(logs[-1].split(': ')[1], 'the continued game waits for player(s) 3')
        self.assertTrue(self.due(job, game, rejoin.START_HOLD_MAX_S))      # never for good

    def test_a_player_nobody_heard_from_is_left_out_after_start_after(self):
        job, logs = self.job([rejoin.slot_key(2)])
        game = {'hosting_since': 1000.0}
        self.assertFalse(self.due(job, game, 89))
        self.assertFalse(self.due(job, game, 91))                           # 2 knocked: waited for
        self.assertFalse(self.due(job, game, 91, present=(1,)))
        gone, _ = self.job([])
        self.assertTrue(self.due(gone, {'hosting_since': 1000.0}, 91))      # nobody knocked: left out at 90 s

    def test_a_first_game_or_an_old_knock_holds_nothing(self):
        job, _ = self.job([rejoin.slot_key(2)])
        job.flow.host_inbox.knocks[rejoin.slot_key(2)] -= rejoin.START_HOLD_MAX_S + 1   # from long before
        self.assertTrue(self.due(job, {'hosting_since': 1000.0}, 91))
        fresh, _ = self.job([rejoin.slot_key(2)])
        fresh.config.rejoin = None                                          # not the round after a restart
        self.assertEqual(nethost.HostJob.knocked_slots(fresh), set())


class DirectHostTellsTheMasterToo(unittest.TestCase):
    """A direct master game's restart word goes to this PC's relay AND the master (its code kept for the continued game:
    L3a's master gave the continued game a new code)."""

    def info(self, relay):
        told = []

        class Master:
            def resync(self, game_id, secret, word):
                told.append(word)
        job = types.SimpleNamespace(own_slot=lambda: 1, flow=types.SimpleNamespace(session_info={'game_name': 'G'}, log=print),
                                    config=types.SimpleNamespace(port=47000), lan_candidates=lambda: ['192.168.1.5'], net={})
        start = types.SimpleNamespace(mode='direct' if relay else 'relay', clients=3, token='', relay=relay)
        game = {'master': Master(), 'public': False, 'code': OLD_CODE, 'game_id': OLD_ID, 'secret': 's' * 32,
                'names': {}, 'open': [], 'rejoin': 1}
        return nethost.HostJob.rejoin_info(job, start, game), told

    def test_direct_mode_tells_both(self):
        info, told = self.info(relay=object())
        self.assertNotIn('tell', info)                     # the relay is this PC's: netlobby tells it (control file)
        self.assertTrue(callable(info['master_tell']))
        written, logs = [], []
        tell = netlobby.also_tell(lambda word: written.append(word) or True, info['master_tell'], logs.append)
        self.assertTrue(tell('2:abc'))
        tell.settle(5)   # resync-net: the master's copy goes beside the restart
        self.assertEqual((written, told), (['2:abc'], ['2:abc']))

        def broken(word):
            raise OSError('master down')
        failing = netlobby.also_tell(lambda word: True, broken, logs.append)
        self.assertTrue(failing('1'))   # the relay's answer counts
        failing.settle(5)
        self.assertIn('rejoin: the master was not told 1: OSError: master down', logs)

    def test_master_word_beside_the_restart(self):
        """resync-net: the relay's word returns at once while the master's copy waits; the words reach the master in
        their order; X4MP_RESYNC_NET=0 sends it on the restart's path as before."""
        import threading
        from unittest import mock
        gate, told, logs = threading.Event(), [], []

        def slow(word):
            gate.wait(5)
            told.append(word)
        tell = netlobby.also_tell(lambda word: True, slow, logs.append)
        self.assertTrue(tell('1'))
        self.assertTrue(tell('2:abc'))
        self.assertEqual(told, [])          # the restart did not wait for the master
        gate.set()
        tell.settle(5)
        self.assertEqual(told, ['1', '2:abc'])
        self.assertTrue(any(line.startswith("resync net: master word '1' ") and line.endswith('sent (beside the restart)')
                            for line in logs), logs)
        with mock.patch.dict('os.environ', {'X4MP_RESYNC_NET': '0'}):
            told.clear()
            netlobby.also_tell(lambda word: True, lambda word: told.append(word), logs.append)('1')
            self.assertEqual(told, ['1'])   # synchronous, as before

    def test_relay_mode_as_before(self):
        info, told = self.info(relay=None)
        self.assertNotIn('master_tell', info)
        self.assertTrue(info['tell']('1'))
        self.assertEqual(told, ['1'])

    def test_the_watch_of_a_direct_host_tells_both(self):
        info, told = self.info(relay=object())
        with tempfile.TemporaryDirectory() as folder:
            run = Path(folder)
            flow = types.SimpleNamespace(state=types.SimpleNamespace(stick=lambda **kw: None))
            start = types.SimpleNamespace(slot=1, host_slot=1, arm_at=time.time(), snapshot=None)
            with mock.patch.object(netlobby.progress, 'rejoin', lambda *args: None):
                watch = netlobby.rejoin_watch(flow, start, object(), run, print, info)
            self.assertTrue(watch.told('1'))
            self.assertEqual(told, ['1'])
            self.assertIn('resync 1', (run / netlobby.session.RELAY_CONTROL).read_text())


class RelayPathJoinerFindsTheContinuedGame(unittest.TestCase):
    """The master / relay path (the joiner rejoins by the code: rejoin.join_text): a lookup that finds nothing (the
    ended game's code reserved for its restart) or still the old game is asked again; the continued game is joined."""

    def test_by_code_through_the_wait(self):
        info = {'role': 'join', 'mode': 'relay', 'slot': 2, 'code': OLD_CODE, 'game_id': OLD_ID}
        self.assertEqual(rejoin.join_text(info, {}), f'JOINCODE|{OLD_CODE}')
        answers = [fakes.MasterError('not_found', 'no game has this code'), {'game_id': OLD_ID},
                   fakes.MasterError('not_found', 'no game has this code'), {'game_id': OLD_ID}, {'game_id': NEW_ID}]

        class Master:
            def code(self, code):
                answer = answers.pop(0)
                if isinstance(answer, Exception):
                    raise answer
                return answer
        job = netjoin.JoinJob.__new__(netjoin.JoinJob)
        logs = []
        job.flow = types.SimpleNamespace(config=types.SimpleNamespace(rejoin=dict(info)), log=logs.append,
                                         net={'masterclient': types.SimpleNamespace(MasterError=fakes.MasterError)})
        job.show, slept = (lambda *args, **kwargs: None), []
        job.sleep = slept.append
        with mock.patch.object(netplay, 'master_error_types', lambda net: (fakes.MasterError,)):
            found = job.look_up(Master(), OLD_CODE, None, None)
        self.assertEqual(found['game_id'], NEW_ID)
        self.assertEqual(len(slept), 4)                     # not found, then the old game, twice: asked again each time
        self.assertEqual([line.split('(')[1] for line in logs],   # each answer once in the log
                         ['no game has this code): asking again', 'the code still names the game before the resync): asking again'])


class ResyncRestartAndPreUploadOverlapTests(unittest.TestCase):
    """Phase 2 overlap: /restart invokes prepare_ahead, early_pack reuses pack-ahead, and PreUpload overlaps
    create_game + upload with X4 returning to the start menu (and cleans up cleanly on mismatch/cancel)."""

    def tearDown(self):
        from lockstep.launcher import netkeep, netkit
        nethost.cancel_pre_upload()
        netkit.drop_packs_ahead()
        netkeep.drop_all()

    def test_restart_phase_invokes_on_saved_prepare_ahead_once(self):
        with tempfile.TemporaryDirectory() as tmp:
            run = Path(tmp)
            saved_entry = {'id': 'r1', 'save': run / 'save.xml.gz', 'players': 2, 'label': 't100', 'tick': 100}
            seen = []
            watch = rejoin.Watch('host', run, time.time(), log=lambda *_: None, tell=lambda w: True,
                                 where=lambda: '2:-:-:-', own_relay=True, on_saved=seen.append)
            watch.phase = 'restart'
            watch.since = time.time() - rejoin.RESTART_TELL_S - 1
            watch.saved = saved_entry
            watch.poll()
            watch.poll()
            self.assertEqual(seen, [saved_entry])

    def test_early_pack_reuses_pack_ahead_and_skips_when_pre_upload_covers(self):
        from lockstep.launcher import netkit
        with tempfile.TemporaryDirectory() as tmp:
            snap = Path(tmp) / 'session-save.xml.gz'
            snap.write_bytes(b'x' * 128)
            files = types.SimpleNamespace(snapshot=snap, sha256='12' * 32)
            ended = []
            logs = []
            job = nethost.HostJob.__new__(nethost.HostJob)
            cfg = types.SimpleNamespace(master_url='http://example.invalid', rejoin={'game_id': OLD_ID})
            job.flow = types.SimpleNamespace(config=cfg, log=logs.append,
                                             backend=types.SimpleNamespace(work_folder=lambda: Path(tmp) / 'work'))
            job.on_end = ended.append

            class FakePackJob:
                def __init__(self, source, destination, preset=None):
                    self.source = Path(source)
                    self.destination = Path(destination)
                    self.stopped = False

                def stop(self):
                    self.stopped = True

            with mock.patch.object(nethost, 'pack_wanted', return_value=True), \
                 mock.patch('lockstep.launcher.savepack.PackJob', FakePackJob):
                ahead = netkit.start_pack_ahead(files, Path(tmp) / 'up', log=lambda *_: None)
                got = job.early_pack(files)
            self.assertIs(got, ahead)
            self.assertEqual(ended, [ahead.stop])
            self.assertTrue(any('reusing the continued save pack started ahead' in l for l in logs))

            # When an active PreUpload already covers this snapshot, early_pack skips redundant packing
            fake_pre = types.SimpleNamespace(
                cancelled=threading.Event(), done=threading.Event(), ok=False,
                snapshot_key=str(snap.resolve()), cancel=lambda: None,
            )
            with nethost._PRE_UPLOAD_LOCK:
                nethost._PRE_UPLOAD[0] = fake_pre
            self.assertIsNone(job.early_pack(files))

    def test_pre_upload_overlaps_and_claims_on_match_and_deletes_on_mismatch(self):
        from lockstep.launcher import netkeep, netkit
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            dll = root / 'gate.dll'
            dll.write_bytes(b'dll')
            save = root / 'session-save.xml.gz'
            save.write_bytes(b'gz-data')
            overlay = root / 'overlay'
            overlay.mkdir()
            recipe = {'players': 2, 'mode': 'coop', 'open': [], 'minutes': 0,
                      'session': {'base_start': 'x4ep1_gamestart_discover', 'snapshot': {'path': str(save)}}}
            (overlay / 'play-recipe.json').write_text(json.dumps(recipe), encoding='utf-8')
            files = netkit.SessionFiles(overlay=overlay, snapshot=save, recipe=recipe,
                                        players=2, sha256=netkit.sha256_file(save))
            kit = types.SimpleNamespace(gate_dll=dll, sessions=root / 'sessions', release='0.29.0', kind='checkout')
            config = netplay.FlowConfig(kit=kit, release='0.29.0', master_url='http://example.invalid',
                                        port=47200, rejoin={'game_id': OLD_ID, 'secret': 's' * 32})
            saved = {'save': save, 'players': 2, 'game_name': 'Friday', 'names': {1: 'Host', 2: 'Wing'}}
            req = netplay.parse_request('CONTINUE|0|0123456789abcdef|Friday|slot=1')
            self.assertIsNotNone(req)

            created_calls = []
            uploaded_files = []
            deleted_calls = []

            class FakeMaster:
                def create_game(self, name, public, release, players_max, save_sha256, continues=None, **kw):
                    created_calls.append((name, public, players_max, save_sha256, continues))
                    return {'game_id': NEW_ID, 'code': OLD_CODE, 'secret': 'a' * 32, 'host_ticket': 'b' * 32}

                def upload(self, game_id, secret, name, path):
                    uploaded_files.append((game_id, name, Path(path).stat().st_size))

                def heartbeat(self, game_id, auth, tick=0, state='lobby'):
                    pass

                def delete(self, game_id, secret):
                    deleted_calls.append((game_id, secret))

            master = FakeMaster()
            kept = netkeep.Kept((47200, 47200), None, None, lambda m: None,
                                reach={'tcp': True, 'udp': True, 'ip': '1.2.3.4'},
                                echo=(True, 12), pings={'eu': 20})
            netkeep.park(kept)

            logs = []
            with mock.patch.object(netkit, 'milestone_session', return_value=files), \
                 mock.patch.object(netkit, 'session_unlimited', lambda k, f, l: f), \
                 mock.patch.object(nethost.session, 'adaptive_window', return_value=True):
                pre = nethost.start_pre_upload(
                    config=config, net={'masterclient': types.SimpleNamespace(MasterError=fakes.MasterError)},
                    master_fn=lambda: (master, ''), saved=saved, request=req,
                    rejoin_info={'game_id': OLD_ID, 'secret': 's' * 32},
                    work_dir=root / 'work', chat_name='Host', log=logs.append,
                )
                self.assertTrue(pre.done.wait(5))
            self.assertTrue(pre.ok, logs)
            self.assertEqual(len(created_calls), 1)
            self.assertEqual(created_calls[0][4], {'game_id': OLD_ID, 'secret': 's' * 32})
            self.assertEqual(sorted(x[1] for x in uploaded_files),
                             sorted([netkit.SESSION_JSON, netkit.SESSION_SAVE, netkit.RECIPE]))
            # netkeep must still be parked (peeked, NOT popped!) so Round 2's HostJob reuses it too
            self.assertIsNotNone(netkeep.peek((47200, 47200)))

            # Claiming with the exact matching key returns pre without deleting the master game
            match_key = nethost.pre_upload_match_key(files, 'Friday', False, 2, (), False, 1, OLD_ID, True, None)
            claimed = nethost.take_pre_upload(match_key, log=logs.append)
            self.assertIs(claimed, pre)
            self.assertTrue(claimed.claimed)
            self.assertEqual(deleted_calls, [])
            if claimed.heartbeat is not None:
                claimed.heartbeat.stop()

            # Start another PreUpload and claim with a MISMATCHED key (direct changed False): must delete at master
            with mock.patch.object(netkit, 'milestone_session', return_value=files), \
                 mock.patch.object(netkit, 'session_unlimited', lambda k, f, l: f), \
                 mock.patch.object(nethost.session, 'adaptive_window', return_value=True):
                pre2 = nethost.start_pre_upload(
                    config=config, net={'masterclient': types.SimpleNamespace(MasterError=fakes.MasterError)},
                    master_fn=lambda: (master, ''), saved=saved, request=req,
                    rejoin_info={'game_id': OLD_ID, 'secret': 's' * 32},
                    work_dir=root / 'work2', chat_name='Host', log=logs.append,
                )
                self.assertTrue(pre2.done.wait(5))
            wrong_key = nethost.pre_upload_match_key(files, 'Friday', False, 2, (), False, 1, OLD_ID, False, None)
            self.assertIsNone(nethost.take_pre_upload(wrong_key, log=logs.append))
            self.assertEqual(deleted_calls, [(NEW_ID, 'a' * 32)])


class PreUploadAfterTheHostsResync(unittest.TestCase):
    """What netlobby does when a host's resync has ended the round, with the real saved-games code (24 Dec: it called a function savedgames
    does not have; the host's launcher died there, his X4 stood on the ended page and nobody could join again)."""

    def ended(self, root):
        folder = root / 'run/saves/player'
        folder.mkdir(parents=True)
        save = folder / 'Friday-desync-t3151.xml.gz'
        save.write_bytes(b'the world')
        sha = hashlib.sha256(save.read_bytes()).hexdigest()
        (folder / 'Friday-desync-t3151.json').write_text(json.dumps({
            'format': savedgames.SIDECAR_FORMAT, 'kind': 'player', 'name': 'desync-t3151', 'save_file': 'desync', 'tick': 3151, 'file': save.name,
            'sha256': sha, 'session': {'players': 2, 'mode': 'coop'}, 'recipe': {'players': 2}, 'slots': {}}), encoding='utf-8')
        info = {'game_id': 'c' * 16, 'secret': 's' * 32, 'name': 'Friday', 'slot': 1, 'players': 2}
        result = {'rejoin': {'role': 'host', 'save': str(save), 'save_id': sha[:16], 'tick': 3151}, 'rejoin_info': info}
        config = types.SimpleNamespace(kit=types.SimpleNamespace(gate_dll=root / 'gate.dll'))
        flow = types.SimpleNamespace(config=config, master=lambda: (None, ''), net={}, saved_game=lambda save_id: None)
        lobby = types.SimpleNamespace(run_dir=root / 'run', install=None)
        return save, sha, types.SimpleNamespace(master_url='http://127.0.0.1:1'), flow, lobby, result

    def test_the_resyncs_save_is_handed_over(self):
        with tempfile.TemporaryDirectory() as tmp:
            save, sha, o, flow, lobby, result = self.ended(Path(tmp))
            with mock.patch.object(nethost, 'pre_upload_on', return_value=True), \
                 mock.patch.object(nethost, 'start_pre_upload', return_value='started') as start:
                self.assertEqual(netlobby.start_resync_pre_upload(o, flow, lobby, result, print), 'started')
            given = start.call_args.kwargs
            self.assertEqual((Path(given['saved']['save']), given['saved']['id'], given['request'].save), (save, sha[:16], sha[:16]))

    def test_its_switches(self):
        self.assertEqual([nethost.pre_upload_on(None, env) for env in (
            {}, {'X4MP_PRE_UPLOAD': '0'}, {'X4MP_PRE_UPLOAD': '1'}, {'X4MP_PRE_UPLOAD': '1', 'X4MP_RESYNC_NET': '0'})],
            [True, False, True, False])

    def test_switched_off_nothing_is_uploaded_ahead(self):
        """As every resync ran before: the host's next round finds no game made ahead and makes its own (host_master)."""
        with tempfile.TemporaryDirectory() as tmp, mock.patch.dict('os.environ'):
            nethost.os.environ['X4MP_PRE_UPLOAD'] = '0'
            _, _, o, flow, lobby, result = self.ended(Path(tmp))
            with mock.patch.object(nethost, 'start_pre_upload') as start:
                self.assertIsNone(netlobby.start_resync_pre_upload(o, flow, lobby, result, print))
            start.assert_not_called()
            self.assertIsNone(nethost.take_pre_upload(('any', 'game')))

    def test_whatever_fails_in_it_the_resync_goes_on(self):
        with tempfile.TemporaryDirectory() as tmp:
            _, _, o, flow, lobby, result = self.ended(Path(tmp))
            for broken in (AttributeError('no such function'), RuntimeError('anything')):
                said = []
                with mock.patch.object(nethost, 'pre_upload_on', return_value=True), mock.patch.object(savedgames, 'entry', side_effect=broken):
                    self.assertIsNone(netlobby.start_resync_pre_upload(o, flow, lobby, result, said.append))
                self.assertTrue(any('goes on without' in line for line in said), said)


if __name__ == '__main__':
    unittest.main()
