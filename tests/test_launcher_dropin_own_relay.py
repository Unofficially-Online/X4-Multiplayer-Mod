"""Drop-in slots on the host's own relay (11 Dec, docs/NETPLAY.md "Drop-in games without the server"): a LAN or
invite-code game, and with the master opt-in a direct game, offers its drop-in slots; a late joiner gets a late start
against the host's relay and its join files through the host's TCP lobby port; the host's relay runs the join path.
Real flows (nethost, netjoin, netlan) against the fakes of tests/netplay_fakes.py, real sockets on loopback only; no X4,
no relay process, no master or remote host."""
import hashlib
import sys
import tempfile
import time
import unittest
from pathlib import Path
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'src'))
sys.path.insert(0, str(Path(__file__).resolve().parent))
from lockstep.launcher import hotjoin, joinfiles, lobby, netlan, netlobby, netplay  # noqa: E402
import netplay_fakes as fakes  # noqa: E402
from test_launcher_hotjoin import TOKEN, package_for  # noqa: E402
from test_launcher_netlobby import FakeGame, fake_overlay  # noqa: E402
from test_launcher_netplay import FlowCase  # noqa: E402
from lockstep.launcher import masterclient, nethost, netjoin, netkit, rejoin  # noqa: E402
from lockstep.master import server  # noqa: E402
from master_support import MasterLimits, free_relay_ports  # noqa: E402


def setUpModule():
    # Drop-in joins are off in 0.27.0 (netplay.DROP_IN_JOINS: lobby joins only); their paths stay and are tested on
    drop_in = mock.patch.object(netplay, 'DROP_IN_JOINS', True)
    drop_in.start()
    unittest.addModuleCleanup(drop_in.stop)


class LobbyJoinsOnly(FlowCase):
    """0.27.0 (owner, 17 Dec): every player joins in the lobby before the host starts. A HOST with drop-in slots fails
    at once; a join at a running game gets one line; a resync's next round is never refused."""

    def setUp(self):
        super().setUp()
        off = mock.patch.object(netplay, 'DROP_IN_JOINS', False)
        off.start()
        self.addCleanup(off.stop)

    def test_a_host_with_drop_in_slots_fails_at_once(self):
        master = fakes.FakeMaster()
        files = fakes.make_session(self.root / 'host-session', 2, open_slots=(2,))
        host = self.flow('host', fakes.network(master, fakes.FakeNat(reachable=True)), host_files=files)
        host.request('HOST|1|1+1|')
        deadline = time.monotonic() + 10
        while host.state.phase != 'error' and time.monotonic() < deadline:
            time.sleep(0.05)
        self.assertEqual(host.state.phase, 'error', host.logs[-4:])
        self.assertEqual(host.state.lines[0], netplay.DROP_IN_OFF_LINE)
        self.assertEqual(master.games, {})                       # nothing registered, nothing to join

    def test_a_continue_with_late_players_fails_and_a_resync_round_is_not_refused(self):
        late = netplay.parse_request('CONTINUE|0|' + 'a' * 16 + '|Friday|players=3|open=3')
        with self.assertRaises(netplay.JobFailed) as caught:
            nethost.lobby_only_check(late, mock.Mock(rejoin=None))
        self.assertEqual(caught.exception.lines[0], netplay.DROP_IN_OFF_LINE)
        nethost.lobby_only_check(late, mock.Mock(rejoin={'names': {}}))   # a resync's next round: the same game
        nethost.lobby_only_check(netplay.parse_request('HOST|1|3|'), mock.Mock(rejoin=None))   # a lobby game

    def test_a_join_at_a_running_game_gets_one_line(self):
        refused = mock.Mock(code='started', why='the game has started and takes no more players')   # the master's 409
        self.assertEqual(netjoin.joined_full_line(refused), (netplay.STARTED_LINE,))
        self.assertEqual(netplay.STARTED_LINE,
                         'This game has already started. In this version players join in the lobby before the host starts.')
        job = netjoin.JoinJob.__new__(netjoin.JoinJob)
        job.flow = mock.Mock(net={})
        for why in ('the game runs and takes no more players', 'the game runs and has no drop-in slot free'):
            with self.assertRaises(netplay.JobFailed) as caught:   # a LAN host's refusal (netlan.GameHost.refusal)
                job.refused({'why': why}, mock.Mock(), '127.0.0.1', 1)
            self.assertEqual(caught.exception.lines, (netplay.STARTED_LINE,))
        with self.assertRaises(netplay.JobFailed) as caught:   # any other refusal says the host's words as before
            job.refused({'why': 'the game is full'}, mock.Mock(), '127.0.0.1', 1)
        self.assertEqual(caught.exception.lines, ('The host refused:', 'the game is full'))

    def test_the_lan_host_refuses_a_join_once_its_game_runs(self):
        host = netlan.GameHost.__new__(netlan.GameHost)
        host.game_id, host.public, host.token, host.release, host.kit = '', True, '', 'r1', 'k'
        host.clients, host.host_slot, host.players, host.played, host.late_given = 2, 1, {2: object()}, set(), {}
        host.late_start = object()
        with mock.patch.object(netlan.game, 'build_refusal', return_value=None), \
                mock.patch.object(netlan.game, 'local_build', return_value=None):
            self.assertEqual(host.refusal({'release': 'r1'}), 'the game runs and takes no more players')


class LanDropIn(FlowCase):
    def lan_host(self, request='HOST|0|1+1|', players=2, open_slots=(2,)):
        files = fakes.make_session(self.root / 'host-session', players, open_slots=open_slots)
        host = self.flow('host', fakes.network(None), master_url=None, host_files=files)
        host.request(request)
        start = host.take_start(timeout=10)
        self.assertIsNotNone(start, (host.state.lines, host.logs[-6:]))
        return host, start

    def joiner(self, name, host):
        joiner = self.flow(name, fakes.network(None), master_url=None)
        address, port, token = lobby.parse_invite(host.copy_text)
        joiner.backend.clipboard = host.copy_text.replace(address, '127.0.0.1')   # the test's host is this PC
        joiner.request('JOIN')
        return joiner

    def test_a_lan_game_offers_its_drop_in_slot_and_a_late_joiner_gets_it(self):
        host, start = self.lan_host()   # the host alone is the whole common load: it starts at once
        # the adaptive window runs with open slots too (1d414f200, 21 Dec); the joiner's start must say the same
        self.assertEqual((start.mode, start.open_slots, start.adaptive), ('lan', (2,), True))
        self.assertIsNotNone(start.relay)                       # this PC's own relay: no server
        self.assertTrue(any("join on this PC's relay" in line for line in host.logs), host.logs[-5:])
        joiner = self.joiner('joiner', host)
        late = joiner.take_start(timeout=20)
        self.assertIsNotNone(late, (joiner.state.lines, joiner.logs[-6:]))
        self.assertEqual((late.slot, late.late, late.mode, late.relay_host, late.port, late.token, late.files_port),
                         (2, True, 'lan', '127.0.0.1', self.port, start.token, self.port))
        self.assertEqual(late.adaptive, start.adaptive)
        self.assertEqual(joiner.backend.installed, [])          # the hot join starts X4 with the join save
        command = self.builds[0]
        self.assertEqual(command[command.index('--open') + 1], '2')   # the joiner's overlay keeps the open slot
        # the slot is held while it joins: the next one is told there is none
        other = self.joiner('other', host)
        self.wait_phase(other, 'error', 20)
        self.assertIn('no drop-in slot free', ' '.join(other.state.lines))
        # the relay says the join failed: the slot is free again for the next player
        host.relay_line('NATIVE_GATE JOIN slot=2 failed joiner_lost:cancelled')
        third = self.joiner('third', host)
        again = third.take_start(timeout=20)
        self.assertIsNotNone(again, (third.state.lines, third.logs[-6:]))
        self.assertEqual((again.slot, again.late), (2, True))

    @mock.patch.dict('os.environ', {netplay.AUTO_OPEN_ENV: '0'})
    def test_a_drop_in_player_before_the_start_waits_and_the_common_load_starts_without_it(self):
        """With the places fixed when the lobby opens (X4MP_AUTO_OPEN=0). As shipped they are fixed at Start and who is
        there loads with everybody: test_launcher_drop_in_places."""
        files = fakes.make_session(self.root / 'host-session', 3, open_slots=(3,))
        host = self.flow('host', fakes.network(None), master_url=None, host_files=files, auto_start=False)
        host.request('HOST|0|2+1|')
        self.wait_phase(host, 'hosting')
        first = self.joiner('first', host)     # the common load's slot first
        self.wait_phase(first, 'waiting', 20)
        second = self.joiner('second', host)   # then the drop-in slot
        self.wait_phase(second, 'waiting', 20)
        self.assertTrue(any('while it runs' in line for line in second.state.lines), second.state.lines)
        self.assertTrue(fakes.wait_for(lambda: self.fields(host).get('can_start'), 20), host.state.lines)
        self.assertTrue(any('1 drop-in slot' in line for line in host.state.lines), host.state.lines)
        host.request('START')
        start = host.take_start(timeout=30)    # slot 2 ready is the whole common load
        self.assertIsNotNone(start, host.state.lines)
        self.assertEqual(start.open_slots, (3,))
        normal = first.take_start(timeout=20)
        late = second.take_start(timeout=20)
        self.assertEqual((normal.slot, normal.late), (2, False))
        self.assertEqual((late.slot, late.late, late.files_port), (3, True, self.port))
        self.assertEqual(len(first.backend.installed), 1)
        self.assertEqual(second.backend.installed, [])

    def test_the_join_files_come_through_the_lobby_port(self):
        host, start = self.lan_host()
        save_dir = host.backend.save_folder() / 'mpjoin'
        save_dir.mkdir(parents=True)
        save = b'<savegame/>' * 500
        package = package_for(save, tick=902, clients=2)
        sha = hashlib.sha256(package).hexdigest()
        (save_dir / 'j902.xml.gz').write_bytes(save)
        (save_dir / 'j902.x4join').write_bytes(package)
        host.relay_line(f'NATIVE_GATE JOIN slot=2 saved slot=1 tick=902 bytes=1 package={sha} portable={"a" * 32}')
        host.relay_line(f'NATIVE_GATE JOIN slot=2 ready saver=1 package={sha}')
        with tempfile.TemporaryDirectory() as tmp:
            got_save, got_package, loaded = hotjoin.fetch_files('127.0.0.1', self.port, start.token, 2,
                                                                {'tick': 902, 'package_sha': sha}, Path(tmp), log=lambda *a: None)
            self.assertEqual((got_save.read_bytes(), got_package.read_bytes(), loaded['sha']), (save, package, sha))
            record = joinfiles.fetch_session('127.0.0.1', self.port, start.token, 2, tmp)
        self.assertEqual((record['window'], record['clients']), (None, 2))
        # the relay took the slot: it is held for good (no 'failed' row)
        self.assertTrue(fakes.wait_for(lambda: any('serving j902' in line for line in host.logs)), host.logs[-4:])
        with self.assertRaises(joinfiles.FetchError) as refused:   # another token's mac
            joinfiles.fetch('127.0.0.1', self.port, 'f' * 32, 2, 'j902.xml.gz', Path(self.root) / 'x', retries=0)
        self.assertIn('mac', str(refused.exception))


class GameHostSlots(unittest.TestCase):
    """netlan.GameHost's drop-in slots without a flow: the order before the start, the late starts, the relay's rows."""

    def test_order_hold_and_release(self):
        folder = fakes.Folder()
        self.addCleanup(folder.cleanup)
        host = netlan.GameHost(fakes.free_port_pair(), 4, 'r', 'k', netlan.AllowList(folder.path / 'allow.txt'),
                               log=lambda *a: None)
        self.addCleanup(host.close)
        host.open_slots = frozenset({3, 4})
        host.public = True
        self.assertEqual(host.free_slots(), [2, 3, 4])          # the common load's slot first
        host.start(1800000000, TOKEN)
        self.assertEqual(host.free_slots(), [3, 4])             # once it runs: only drop-in slots
        host.late_given[3] = time.monotonic()
        self.assertEqual(host.free_slots(), [4])
        host.relay_row(4, 'catching_up')
        self.assertEqual(host.free_slots(), [])
        self.assertEqual(host.refusal({'join': 1, 'release': 'r'}), 'the game runs and has no drop-in slot free')
        host.relay_row(4, 'failed')                              # the relay failed slot 4's join: free again
        self.assertEqual(host.free_slots(), [4])
        host.late_given[3] = time.monotonic() - host.LATE_HOLD_S - 1   # a late start the relay never took
        self.assertEqual(host.free_slots(), [3, 4])


class OwnRelayCommand(unittest.TestCase):
    def test_the_hosts_relay_runs_the_join_path_for_the_drop_in_slots(self):
        folder = fakes.Folder()
        self.addCleanup(folder.cleanup)
        overlay = folder.path / 'overlay'
        fake_overlay(overlay, config='X4LAN_CONFIG.native_gate_pilot_window = {40,640}\nX4LAN_CONFIG.native_gate_lookahead = 1\n')
        snapshot = folder.path / 'save.xml.gz'
        snapshot.write_bytes(b'SAVE')
        run_dir = folder.path / 'run'
        run_dir.mkdir()
        plan = netplay.RelayPlan(port=47000, token='ab' * 16, allow_file=folder.path / 'allow.txt', allow_from=())
        start = netplay.SessionStart(slot=1, clients=3, relay_host='127.0.0.1', port=47000, token='ab' * 16,
                                     arm_at=1800000000, overlay=overlay, snapshot=snapshot, mode='lan', relay=plan,
                                     open_slots=(3,))
        commands = []

        class Proc:
            pid = 4242

            def __init__(self, command, **kwargs):
                commands.append(command)
        with mock.patch.object(netlobby.subprocess, 'Popen', Proc):
            _relay, relay_log = netlobby.start_relay(lobby.LobbyOptions(lane=1, runs=folder.path / 'runs'), start, run_dir,
                                                     {'relay_pid': None}, lambda: None, lambda text: None)
        relay_log.close()
        command = commands[0]
        self.assertIn('--join', command)
        self.assertEqual(command[command.index('--absent') + 1], '3')
        self.assertEqual(command[command.index('--join-savers') + 1], '1')   # this PC saves; slot 2 plays elsewhere
        self.assertIn('--control-file', command)                           # the host's /resync reaches it
        self.assertEqual(command[command.index('--bind') + 1], '0.0.0.0')


class SlotList(unittest.TestCase):
    def test_a_returning_players_drop_in_place_is_marked_open_in_the_slot_list(self):
        info = netplay.slot_info({'1': 'Ana', '2': 'Ben'}, (), 3, {3: {'start': '', 'open': False}}, opened=(2,))
        self.assertEqual(info, [{'slot': 1, 'last': 'Ana', 'new': False}, {'slot': 2, 'last': 'Ben', 'new': False, 'open': True},
                                {'slot': 3, 'last': '', 'new': True}])
        merged = netplay.merged_slot_info([{'slot': 2, 'last': 'Ben'}], {}, 2, opened=(2,))
        self.assertEqual(merged, [{'slot': 2, 'last': 'Ben', 'new': False, 'open': True}])


class HotJoinFilesAddress(unittest.TestCase):
    def test_the_files_address_is_the_relays_unless_given(self):
        o = hotjoin.HotJoinOptions(relay='192.0.2.1:47000', token=TOKEN, slot=2, overlay=Path('.'))
        self.assertEqual(hotjoin.files_address(o, '192.0.2.1', 47000), ('192.0.2.1', 47000))
        o.files = '192.0.2.1:47001'
        self.assertEqual(hotjoin.files_address(o, '192.0.2.1', 47000), ('192.0.2.1', 47001))
        o.files = 'host.example:1'
        with self.assertRaises(SystemExit):
            hotjoin.files_address(o, '192.0.2.1', 47000)


class PlacesBack(unittest.TestCase):
    def test_every_place_a_player_may_leave_and_take_again_is_named(self):
        self.assertEqual(nethost.places_back((), (2,)), {'rejoin_slots': [2]})
        self.assertEqual(nethost.places_back((2, 4), (3,)), {'rejoin_slots': [2, 3, 4]})
        self.assertEqual(nethost.places_back((2, 3), ()), {'rejoin_slots': [2, 3]})
        self.assertEqual(nethost.places_back((), ()), {})             # an ordinary game: nothing is sent, as before


class BackBehindAQuickResync(FlowCase):
    """28 Dec, a real game: a friend came into an open place of a running game on the host's own relay. The host pressed Resync,
    the friend's launcher left the game to come back into it, and the server refused him his own place until the host gave up
    waiting; then his launcher refused the host's next round. A real server, both launchers' own flows."""
    def setUp(self):
        super().setUp()
        data = tempfile.TemporaryDirectory()
        self.addCleanup(data.cleanup)
        self.master = server.Master(server.MasterOptions(bind='127.0.0.1', http_port=0, echo_port=0, relay_ports=free_relay_ports(),
                                                         data=Path(data.name) / 'data', limits=MasterLimits()), log=lambda line: None).start()
        self.addCleanup(self.master.close)
        self.addCleanup(netjoin.PLACES_KEPT.clear)
        self.addCleanup(lambda: [flow.cancel() for flow in self.flows])
        self.master.probe_passed = lambda ip, ports: True   # the server reaches the host

    def real(self, nat=None):
        net = fakes.network(nat=nat or fakes.FakeNat(reachable=False))
        net.modules['masterclient'] = masterclient
        return net

    def friend(self, name='friend', **config):
        flow = self.flow(name, self.real(), master_url=f'http://127.0.0.1:{self.master.http_port}')
        for key, value in config.items():
            setattr(flow.config, key, value)
        return flow

    def played(self):
        """The host's game runs with one open place, and a friend came into it: (the game at the server, the friend's flow, what
        his next round needs)."""
        host = self.flow('host', self.real(fakes.FakeNat(reachable=True)), master_url=f'http://127.0.0.1:{self.master.http_port}',
                         host_files=fakes.make_session(self.root / 'host-session', 2, open_slots=(2,)))
        host.request('HOST|0|1+1|x')
        self.wait_phase(host, 'hosting', 30)
        host.request('START')
        start = host.take_start(timeout=60)
        self.assertIsNotNone(start, (host.state.lines, host.logs[-6:]))
        host.session_running()
        game = next(iter(self.master.games.values()))
        self.assertEqual((start.mode, game.state, game.open_slots, tuple(game.rejoin_slots)), ('direct', 'started', (2,), ()))
        friend = self.friend()
        friend.request('JOINCODE|' + game.code)
        late = friend.take_start(timeout=60)
        self.assertIsNotNone(late, (friend.state.lines, friend.logs[-6:]))
        self.assertEqual((late.slot, late.late, late.mode), (2, True, 'direct'))
        friend.session_running()
        return host, game, friend, dict(friend.session_info['rejoin'])

    def ends(self, friend, info, where):
        """The friend's session ends for a Resync with the host's word `where`; what his next round starts from."""
        job = friend.job
        result = {'rejoin': {'role': 'join', 'where': where}}
        friend.end_session(result)
        job.thread.join(20)
        self.assertFalse(job.thread.is_alive())
        return rejoin.next_info(result, info, friend.log)

    def test_he_comes_back_into_his_own_place(self):
        _host, game, friend, info = self.played()
        info = self.ends(friend, info, {'kept': True, 'code': game.code})
        again = self.friend('again', rejoin=info)
        again.request('JOINCODE|' + game.code)
        late = again.take_start(timeout=30)
        self.assertIsNotNone(late, (again.state.lines, again.logs[-6:]))
        self.assertEqual((late.slot, late.late, late.mode), (2, True, 'direct'))
        self.assertEqual(netjoin.PLACES_KEPT, {})
        again.session_running()
        job = again.job                              # he leaves for good: the place is left, as ever
        again.end_session({})
        job.thread.join(20)
        self.assertNotIn(2, game.players)

    def ended_page(self, friend, game, word):
        """What X4 does when a Resync ends its session, seconds before the launcher has the session's end: its log tells the
        host's word, and the page asks LEAVE by itself. The rows of 28 Dec's game, read as the launcher reads them."""
        x4 = FakeGame(self.root / 'x4')
        pump = netlobby.Pump(x4, friend, None, log=friend.logs.append).start()
        self.addCleanup(pump.stop)
        where = word.split(':', 1)[1]
        with x4.log_path.open('ab') as log:
            for row in (f'NATIVE_GATE RESYNC_WORD slot=2 word={word} at=13863', f'NATIVE_GATE RESYNC_END_SEEN slot=2 where={where} at=13863',
                        'NATIVE_GATE SESSION_ENDED slot=p2 cause=resync reason=0 tick=13863 text=The game is saved',
                        'LOBBY REQUEST LEAVE'):
                log.write(f'[=ERROR=] 573.86 [X4LAN] {row}\n'.encode())
        self.assertTrue(fakes.wait_for(lambda: any('request LEAVE' in line for line in friend.logs)), friend.logs[-6:])
        self.assertTrue(fakes.wait_for(lambda: 2 not in game.players or netjoin.PLACES_KEPT), friend.logs[-6:])
        for secret in (where, game.code.encode().hex(), '0a00020f', '10.0.2.15'):
            self.assertFalse([line for line in friend.logs if secret in line])
        return rejoin.parse_where(where)

    def test_the_ended_pages_own_leave_does_not_give_his_place_away(self):
        # 28 Dec, the cure's first real game: the page's LEAVE came a second before the session's end, and the place was left
        _host, game, friend, info = self.played()
        where = self.ended_page(friend, game, rejoin.kept_word(rejoin.where_word(game.code, 47328, ['10.0.2.15'])))
        self.assertIn(2, game.players)
        info = self.ends(friend, info, where)
        self.assertIn(2, game.players)
        self.assertEqual(sum('comes back at once' in line for line in friend.logs), 1)
        again = self.friend('again', rejoin=info)
        again.request('JOINCODE|' + game.code)
        late = again.take_start(timeout=30)
        self.assertIsNotNone(late, (again.state.lines, again.logs[-6:]))
        self.assertEqual((late.slot, late.late, late.mode, netjoin.PLACES_KEPT), (2, True, 'direct', {}))

    def test_who_closes_x4_instead_of_coming_back_leaves_the_place(self):
        _host, game, friend, _info = self.played()
        self.ended_page(friend, game, rejoin.kept_word(rejoin.where_word(game.code, 47328, ['10.0.2.15'])))
        job = friend.job
        friend.end_session({})
        job.thread.join(20)
        self.assertEqual((netjoin.PLACES_KEPT, 2 in game.players), ({}, False))

    def test_the_ended_pages_leave_behind_a_whole_resync_leaves_the_place(self):
        _host, game, friend, _info = self.played()
        self.ended_page(friend, game, rejoin.where_word(game.code, 47328, ['10.0.2.15']))
        self.assertEqual((netjoin.PLACES_KEPT, 2 in game.players), ({}, False))

    def test_one_word_goes_with_one_leave(self):
        log = self.root / 'x4ls.log'
        log.write_text('[X4LAN] LOBBY REQUEST LEAVE\n[X4LAN] NATIVE_GATE RESYNC_END_SEEN slot=2 where=4148:b8e2:0a00020f,0 at=9\n'
                       '[X4LAN] LOBBY REQUEST BROWSE\n[X4LAN] LOBBY REQUEST LEAVE\n[X4LAN] LOBBY REQUEST LEAVE\n')
        page = lobby.Request(log)
        self.assertEqual([(page.poll(), page.word) for _ in range(5)],
                         [('LEAVE', ''), ('BROWSE', ''), ('LEAVE', '4148:b8e2:0a00020f,0'), ('LEAVE', ''), (None, '')])

    def test_a_place_the_server_gave_up_is_asked_for_and_a_whole_resync_leaves_it(self):
        _host, game, friend, info = self.played()
        self.ends(friend, info, {'code': game.code})         # the whole Resync: this game ends for him
        self.assertEqual((netjoin.PLACES_KEPT, 2 in game.players), ({}, False))

    def test_a_cancelled_way_back_leaves_the_place(self):
        _host, game, friend, info = self.played()
        info = self.ends(friend, info, {'kept': True, 'code': game.code})
        self.assertIn(2, game.players)
        again = self.friend('again', rejoin=info)
        with mock.patch.object(netjoin.JoinJob, 'look_up', lambda job, *_: job.sleep(60)):
            again.request('JOINCODE|' + game.code)
            self.wait_phase(again, 'joining', 10)
            job = again.job
            again.cancel()
            job.thread.join(20)
        self.assertEqual((netjoin.PLACES_KEPT, 2 in game.players), ({}, False))

    def test_a_way_back_cancelled_before_its_session_runs_leaves_the_place_too(self):
        # one flow for both rounds, as on X4's page: what the first session ended with is not the second one's end
        _host, game, friend, info = self.played()
        friend.config.rejoin = self.ends(friend, info, {'kept': True, 'code': game.code})
        friend.request('JOINCODE|' + game.code)
        self.assertIsNotNone(friend.take_start(timeout=30), (friend.state.lines, friend.logs[-6:]))
        self.assertEqual((netjoin.PLACES_KEPT, 2 in game.players), ({}, True))   # taken up again, no session yet
        job = friend.job
        friend.cancel()
        job.thread.join(20)
        self.assertEqual((netjoin.PLACES_KEPT, 2 in game.players), ({}, False))

    def test_the_hosts_next_round_is_joined_when_he_gave_up_waiting(self):
        _host, game, friend, info = self.played()
        info = self.ends(friend, info, {'kept': True, 'code': game.code})
        client = masterclient.MasterClient(f'http://127.0.0.1:{self.master.http_port}')
        files = fakes.make_session(self.root / 'next', 2)
        new = client.create_game('x', False, friend.config.release, 2, files.sha256, want='relay',
                                 continues={'game_id': game.game_id, 'secret': game.secret})
        self.assertEqual(new['code'], game.code)
        for name, path in netkit.upload_files(files, self.root / 'next-up').items():
            client.upload(new['game_id'], new['secret'], name, path)
        again = self.friend('again', rejoin=info)
        again.request('JOINCODE|' + game.code)
        self.wait_phase(again, 'waiting', 30)
        self.assertIn(2, self.master.games[new['game_id']].players)
        self.assertEqual(netjoin.PLACES_KEPT, {})


class DirectDropIn(FlowCase):
    def hosted(self, reachable, env=''):
        """A game with one open place at the master: (the game as the master has it, the host's start, its NAT)."""
        master, nat = fakes.FakeMaster(), fakes.FakeNat(reachable=reachable)
        files = fakes.make_session(self.root / 'host-session', 2, open_slots=(2,))
        host = self.flow('host', fakes.network(master, nat), host_files=files)
        with mock.patch.dict('os.environ', {netplay.DROPIN_DIRECT_ENV: env}):
            host.request('HOST|1|1+1|')
            start = host.take_start(timeout=10)
        self.assertIsNotNone(start, (host.state.lines, host.logs[-6:]))
        return next(iter(master.games.values())), start, nat

    def test_a_host_the_server_reaches_keeps_his_open_place_on_his_own_relay(self):
        # 27 Dec, a test game: Start alone played on the host's PC and the friend could join; behind the Resync the same place
        # was open at the server's relay, where today's server lets nobody join late
        game, start, _nat = self.hosted(reachable=True)
        self.assertEqual((game['want'], game['direct'], game['open_slots']),
                         ('auto', {'udp_port': self.port, 'tcp_port': self.port}, (2,)))
        self.assertEqual((start.mode, start.open_slots), ('direct', (2,)))
        self.assertIsNotNone(start.relay)
        # 28 Dec: the friend who came late left it for a Resync and was refused his own place: the server is told to give it again
        self.assertEqual(game['rejoin_slots'], (2,))

    def test_a_host_the_server_does_not_reach_plays_over_its_relay_as_before(self):
        game, start, _nat = self.hosted(reachable=False)
        self.assertEqual((game['direct'], start.mode, start.open_slots), (None, 'relay', (2,)))
        self.assertIsNone(start.relay)
        self.assertEqual(game['rejoin_slots'], ())     # its own relay tells the server who left

    def test_by_default_a_continued_game_opens_no_place_the_server_brings_nobody_into(self):
        # nobody knows before the probe whether this PC is reached, and a place left open costs the game Cloudflare
        master = mock.Mock(health=mock.Mock(return_value={'ok': True}), spec=['health'])
        def flow(**config):
            return mock.Mock(config=netplay.FlowConfig(kit=None, release='r', **config), master=lambda: (master, ''))
        with mock.patch.dict('os.environ', {netplay.DROPIN_DIRECT_ENV: ''}):
            self.assertTrue(nethost.server_takes_nobody_late(flow()))
            self.assertFalse(nethost.server_takes_nobody_late(flow(dropin_direct=True)))   # he says his PC is reached
        with mock.patch.dict('os.environ', {netplay.DROPIN_DIRECT_ENV: '1'}):
            self.assertFalse(nethost.server_takes_nobody_late(flow()))

    def test_with_the_switch_a_master_game_puts_its_drop_in_slots_on_the_hosts_relay(self):
        master = fakes.FakeMaster()
        nat = fakes.FakeNat(reachable=True)
        files = fakes.make_session(self.root / 'host-session', 2, open_slots=(2,))
        host = self.flow('host', fakes.network(master, nat), host_files=files)
        host.config.dropin_direct = True
        host.request('HOST|1|1+1|')
        start = host.take_start(timeout=10)
        self.assertIsNotNone(start, (host.state.lines, host.logs[-6:]))
        game = next(iter(master.games.values()))
        self.assertEqual((game['want'], game['direct'], game['open_slots']),
                         ('auto', {'udp_port': self.port, 'tcp_port': self.port}, (2,)))
        self.assertEqual(len(nat.mappings), 1)                  # the ports are mapped as for any direct game
        self.assertEqual((start.mode, start.open_slots), ('direct', (2,)))
        self.assertIsNotNone(start.relay)
        game['lan'] = {'candidates': ['127.0.0.1'], 'udp_port': self.port, 'tcp_port': self.port}
        joiner = self.flow('joiner', fakes.network(master))
        joiner.request('JOINCODE|K7QX-3FNA')
        late = joiner.take_start(timeout=30)
        self.assertIsNotNone(late, (joiner.state.lines, joiner.logs[-6:]))
        self.assertEqual((late.slot, late.late, late.mode, late.relay_host, late.files_port),
                         (2, True, 'direct', '127.0.0.1', self.port))
        self.assertEqual(joiner.backend.installed, [])
        self.assertIs(late.over(), False)
        master.games.clear()   # the host left: the join's wait for the relay ends by this (hotjoin.request)
        self.assertTrue(fakes.wait_for(late.over, 15))

    def test_the_switch_at_0_puts_them_on_the_masters_relay_as_before(self):
        game, start, nat = self.hosted(reachable=True, env='0')
        self.assertEqual((game['want'], game['direct'], start.mode, nat.mappings), ('relay', None, 'relay', []))


if __name__ == '__main__':
    unittest.main()
