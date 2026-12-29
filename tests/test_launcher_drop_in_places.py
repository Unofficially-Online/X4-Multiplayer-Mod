"""A lobby with drop-in slots and the friend who is there before the Start (reports of 26 Dec). HOST '1 player + 1 drop-in
slot': the friend sat on the drop-in slot, their launcher counted them as a late joiner, and a server that brings no player of
this version into a running game refused them at Start, although they came in time. Real master server and launchers over each
road (the server's relay, a TURN server in Cloudflare's place, the host's own line); X4 and the made session are fakes."""
import os
import sys
import tempfile
import threading
import time
import unittest
from pathlib import Path
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
for part in ('src', 'tests', 'tools/dev'):
    if str(ROOT / part) not in sys.path:
        sys.path.insert(0, str(ROOT / part))
from lockstep.launcher import lobby, masterclient, nethost  # noqa: E402
from lockstep.master import relays, server as master_server  # noqa: E402
import master_support  # noqa: E402
import netplay_fakes as fakes  # noqa: E402
from test_cloudflare_turn import FakeTurnServer  # noqa: E402
from test_launcher_netplay import FlowCase  # noqa: E402


class DropInPlaces(FlowCase):
    def server(self, road='server', late=False):
        """The master; late: it reads this version's join package, else as the 0.29.1 server's files do."""
        # (a request its close did not wait for may still write into the folder while that is cleared: WinError 145)
        tmp = tempfile.TemporaryDirectory(ignore_cleanup_errors=True)
        self.addCleanup(tmp.cleanup)
        for patch in (mock.patch.dict(os.environ, {nethost.LOBBY_FIRST_ENV: '1'}),
                      mock.patch.object(relays, 'lane_bytes', lambda: late, create=True)):   # (an older server has none)
            patch.start()
            self.addCleanup(patch.stop)
        more = {}
        if road == 'turn':
            turn = FakeTurnServer('u-test', 'c-test')
            self.addCleanup(turn.close)
            broker = mock.Mock(enabled=True)
            broker.mint.return_value = {'urls': [f'turn:127.0.0.1:{turn.port}?transport=udp'], 'username': 'u-test',
                                        'credential': 'c-test', 'ttl': 3600}
            more = {'turn_broker': broker, 'public_host': '127.0.0.1'}
        self.road = road
        self.master = master_server.Master(master_server.MasterOptions(
            bind='127.0.0.1', http_port=0, echo_port=0, relay_ports=master_support.free_relay_ports(),
            data=Path(tmp.name) / 'data', limits=master_support.MasterLimits(), **more), log=lambda line: None).start()
        self.addCleanup(self.master.close)
        self.addCleanup(lambda: [flow.cancel() for flow in self.flows])
        return f'http://127.0.0.1:{self.master.http_port}'

    def net(self, master=True):
        if not master:
            return fakes.network(fakes.FakeMaster(reachable=False))
        net = fakes.network(nat=fakes.FakeNat(reachable=self.road == 'direct'))
        net.modules['masterclient'] = masterclient
        return net

    def hosting(self, url, request, auto_start=False):
        host = self.flow('host', self.net(bool(url)), master_url=url, auto_start=auto_start)

        def session(players, progress, cancelled, open_slots=(), **kw):
            return fakes.make_session(self.root / f'made-{players}-{"".join(map(str, open_slots))}', players, open_slots=open_slots)
        host.backend.host_session = session
        host.request(request)
        if not auto_start:
            self.wait_phase(host, 'hosting')
        return host

    def comes(self, url, host, name='joiner', players=2):
        """A friend joins the lobby; the host may press Start."""
        joiner = self.flow(name, self.net(bool(url)), master_url=url)
        if url:
            joiner.request('JOINCODE|' + self.fields(host)['code'])
        else:
            invite = self.fields(host)['code']
            joiner.backend.clipboard = invite.replace(lobby.parse_invite(invite)[0], '127.0.0.1')
            joiner.request('JOIN')
        self.assertTrue(fakes.wait_for(lambda: len([p for p in self.fields(host).get('players') or () if p.get('ready')]) == players
                                       and self.fields(host).get('can_start') is True, 15),
                        (host.state.lines, joiner.state.lines, joiner.logs[-8:]))
        return joiner

    def starts(self, host, *joiners):
        if self.road == 'direct':   # the server's probe reached the host's ports
            game = next(iter(self.master.games.values()))
            if game.direct:
                self.master.probes['127.0.0.1'] = {(game.direct['udp_port'], game.direct['tcp_port']): (True, time.monotonic())}
        host.request('START')
        out = []
        for flow in (host, *joiners):
            out.append(flow.take_start(timeout=20))
            self.assertIsNotNone(out[-1], (flow.state.lines, flow.logs[-10:]))
        return out

    def there_before_the_start(self, road, request, mode, path=''):
        url = self.server(road)
        host = self.hosting(url, request)
        mine, theirs = self.starts(host, self.comes(url, host))
        self.assertEqual((mine.clients, mine.open_slots, mine.stand_in), (2, (), ()))
        self.assertEqual((theirs.slot, theirs.open_slots), (2, ()))
        self.assertEqual((mine.mode, theirs.mode, mine.path), (mode, mode, path))
        self.assertEqual(next(iter(self.master.games.values())).open_slots, ())

    def slow_session(self, host):
        """The host's session takes as long as the test wants: (began, go) of each making."""
        made, steps = host.backend.host_session, [(threading.Event(), threading.Event()) for _ in range(4)]
        turns = iter(steps)

        def session(*args, **kw):
            began, go = next(turns)
            began.set()
            go.wait(20)
            return made(*args, **kw)
        host.backend.host_session = session
        return steps

    def comes_while_it_is_made(self, request, *early, road='server'):
        """Start is pressed, the session is being made, and a friend joins the lobby."""
        url = self.server(road)
        host = self.hosting(url, request)
        there = [self.comes(url, host, name, players=2 + k) for k, name in enumerate(early)]
        steps = self.slow_session(host)
        code = self.fields(host)['code']
        host.request('START')
        self.assertTrue(steps[0][0].wait(20), host.logs[-8:])
        late = self.flow('behind', self.net(), master_url=url)
        late.request('JOINCODE|' + code)
        game = next(iter(self.master.games.values()))
        self.assertTrue(fakes.wait_for(lambda: len(game.players) == 2 + len(early), 10), late.logs[-6:])
        for _, go in steps:
            go.set()
        out = []
        for flow in (host, *there, late):
            out.append(flow.take_start(timeout=30))
            self.assertIsNotNone(out[-1], (flow.state.lines, flow.logs[-10:]))
            self.assertFalse(getattr(out[-1], 'late', False), flow.logs[-6:])
        self.assertEqual(game.open_slots, out[0].open_slots)
        return host, out

    def alone_and_one_comes(self, request, **road):
        host, (mine, theirs) = self.comes_while_it_is_made(request, **road)
        self.assertEqual((mine.clients, mine.open_slots, mine.stand_in, theirs.slot), (2, (), (), 2))
        self.assertEqual(len([line for line in host.logs if 'came while the session was being made' in line]), 1)

    def test_a_friend_who_comes_while_the_session_is_made(self):
        self.alone_and_one_comes('HOST|0|1+1|One and one')

    def test_a_friend_who_comes_while_the_session_of_two_players_is_made(self):
        self.alone_and_one_comes('HOST|0|2|Two')   # the page's first choice; hung in 0.29.4 as well

    def test_a_friend_who_comes_while_it_is_made_over_cloudflare(self):
        self.alone_and_one_comes('HOST|0|2|Two', road='turn')

    def test_a_friend_who_comes_while_the_session_is_made_beside_one_who_is_there(self):
        _, (mine, first, behind) = self.comes_while_it_is_made('HOST|0|1+3|One and three', 'early')
        self.assertEqual((mine.clients, mine.open_slots, mine.stand_in), (4, (4,), ()))
        self.assertEqual({first.slot, behind.slot}, {2, 3})

    def test_one_more_who_comes_while_it_is_made_again(self):
        """The second friend finds the first session at the server, in which their place is an open one."""
        url = self.server()
        host = self.hosting(url, 'HOST|0|3|Three')
        steps = self.slow_session(host)
        code = self.fields(host)['code']
        host.request('START')
        game = next(iter(self.master.games.values()))
        friends = []
        for k, name in enumerate(('first', 'second')):
            self.assertTrue(steps[k][0].wait(20), host.logs[-8:])
            friends.append(self.flow(name, self.net(), master_url=url))
            friends[-1].request('JOINCODE|' + code)
            self.assertTrue(fakes.wait_for(lambda: len(game.players) == 2 + k, 10), friends[-1].logs[-6:])
            if k:   # it has read the first session's files before they are replaced
                self.assertTrue(fakes.wait_for(lambda: friends[-1].state.phase == 'waiting', 15), friends[-1].state.lines)
            steps[k][1].set()
        for _, go in steps:
            go.set()
        mine = host.take_start(timeout=30)
        self.assertIsNotNone(mine, (host.state.lines, host.logs[-10:]))
        self.assertEqual((mine.clients, mine.open_slots, mine.stand_in), (3, (), ()))
        self.assertFalse([line for line in host.logs if 'the master did not start the game' in line])
        for friend in friends:
            start = friend.take_start(timeout=20)
            self.assertIsNotNone(start, (friend.state.lines, friend.logs[-10:]))
            self.assertFalse(getattr(start, 'late', False))

    def test_a_friend_who_leaves_again_does_not_hold_the_start(self):
        url = self.server()
        host = self.hosting(url, 'HOST|0|1+1|Gone again')
        steps = self.slow_session(host)
        code = self.fields(host)['code']
        host.request('START')
        self.assertTrue(steps[0][0].wait(20), host.logs[-8:])
        friend = self.flow('gone', self.net(), master_url=url)
        friend.request('JOINCODE|' + code)
        game = next(iter(self.master.games.values()))
        self.assertTrue(fakes.wait_for(lambda: len(game.players) == 2, 10), friend.logs[-6:])
        friend.cancel()
        self.assertTrue(fakes.wait_for(lambda: len(game.players) == 1, 10), friend.logs[-6:])
        steps[0][1].set()
        mine = host.take_start(timeout=30)
        self.assertIsNotNone(mine, (host.state.lines, host.logs[-10:]))
        self.assertEqual((mine.clients, mine.open_slots), (2, (2,)))

    def leaves_while_it_is_made(self, request, *stays):
        """Start is pressed, the session is being made, and the friend who was there leaves."""
        wait = mock.patch.object(nethost, 'GONE_WAIT_S', 0.3)
        wait.start()
        self.addCleanup(wait.stop)
        url = self.server()
        host = self.hosting(url, request)
        stay = [self.comes(url, host, name, players=2 + k) for k, name in enumerate(stays)]
        friend = self.comes(url, host, 'friend', players=2 + len(stays))
        steps = self.slow_session(host)
        host.request('START')
        self.assertTrue(steps[0][0].wait(20), host.logs[-8:])
        friend.request('LEAVE')
        game = next(iter(self.master.games.values()))
        self.assertTrue(fakes.wait_for(lambda: len(game.players) == 1 + len(stays), 10), friend.logs[-6:])
        for _, go in steps:
            go.set()
        return url, host, steps, stay

    def start_given_back(self, request):
        url, host, steps, _ = self.leaves_while_it_is_made(request)
        self.assertTrue(fakes.wait_for(lambda: host.state.phase == 'hosting' and 'left while the game was being made'
                                       in host.state.lines[0], 15), (host.state.lines, host.logs[-10:]))
        self.assertIsNone(host.take_start(timeout=1))   # the host decides anew, nothing starts by itself
        self.assertFalse(steps[1][0].is_set())
        return url, host

    def test_a_friend_who_leaves_while_it_is_made_gives_the_start_back(self):
        """The host waited for good: 'this session is made for 2 players'."""
        url, host = self.start_given_back('HOST|0|1+1|Told')
        self.assertIs(self.fields(host).get('can_start'), True, host.state.lines)
        mine, theirs = self.starts(host, self.comes(url, host, 'again'))   # they come back: with everybody, as ever
        self.assertEqual((mine.clients, mine.open_slots, theirs.slot), (2, (), 2))
        self.assertFalse(getattr(theirs, 'late', False))

    def test_the_host_goes_on_alone_after_that(self):
        _, host = self.start_given_back('HOST|0|2|Told')
        mine, = self.starts(host)
        self.assertEqual((mine.clients, mine.open_slots), (2, (2,)))

    def test_with_somebody_else_there_the_game_starts_without_who_left(self):
        """As before: the place of the one who left is parked."""
        _, host, _, (stays,) = self.leaves_while_it_is_made('HOST|0|3|Told', 'stays')
        mine, theirs = host.take_start(timeout=20), stays.take_start(timeout=20)
        self.assertEqual((mine.clients, mine.open_slots, mine.stand_in, theirs.slot), (3, (), (3,), 2))

    def test_beside_an_open_place_the_game_is_made_again_without_who_left(self):
        """The relay parks nobody beside a drop-in place: the host and the friend who stayed waited for good."""
        _, host, _, (stays,) = self.leaves_while_it_is_made('HOST|0|4|Told', 'stays')
        mine, theirs = host.take_start(timeout=30), stays.take_start(timeout=30)
        self.assertIsNotNone(mine, (host.state.lines, host.logs[-10:]))
        self.assertEqual((mine.clients, mine.open_slots, mine.stand_in, theirs.slot), (4, (3, 4), (), 2))

    def test_there_in_time_over_the_servers_relay(self):
        self.there_before_the_start('server', 'HOST|0|1+1|One and one', 'relay')

    def test_there_in_time_over_cloudflare(self):
        self.there_before_the_start('turn', 'HOST|0|1+1|One and one', 'relay', 'turn')

    def test_there_in_time_over_the_hosts_own_line(self):
        self.there_before_the_start('direct', 'HOST|0|1+1|One and one', 'direct')

    def test_two_players_and_no_drop_in_slot_as_before(self):
        self.there_before_the_start('server', 'HOST|0|2|Two', 'relay')

    def test_there_in_time_on_the_local_network(self):
        self.road = 'lan'
        with mock.patch.dict(os.environ, {nethost.LOBBY_FIRST_ENV: '1'}):
            self.addCleanup(lambda: [flow.cancel() for flow in self.flows])
            host = self.hosting(None, 'HOST|0|1+1|One and one')
            mine, theirs = self.starts(host, self.comes(None, host))
        self.assertEqual((mine.clients, mine.open_slots, mine.stand_in), (2, (), ()))
        self.assertEqual((theirs.slot, theirs.open_slots), (2, ()))

    def test_only_the_empty_places_stay_open(self):
        url = self.server()
        host = self.hosting(url, 'HOST|0|1+2|One and two')
        mine, theirs = self.starts(host, self.comes(url, host))
        self.assertEqual((mine.clients, mine.open_slots, mine.stand_in, theirs.slot), (3, (3,), (), 2))
        self.assertEqual(next(iter(self.master.games.values())).open_slots, (3,))

    def test_everybody_there_uses_every_place(self):
        url = self.server()
        host = self.hosting(url, 'HOST|0|2+1|Two and one')
        first = self.comes(url, host)
        second = self.comes(url, host, 'second', players=3)
        mine, one, two = self.starts(host, first, second)
        self.assertEqual((mine.clients, mine.open_slots, mine.stand_in), (3, (), ()))
        self.assertEqual({one.slot, two.slot}, {2, 3})

    def test_the_host_alone_starts_as_before(self):
        url = self.server()
        host = self.hosting(url, 'HOST|0|1+1|Alone')
        self.assertTrue(fakes.wait_for(lambda: self.fields(host).get('can_start') is True, 10), host.state.lines)
        mine, = self.starts(host)
        self.assertEqual((mine.clients, mine.open_slots), (2, (2,)))
        self.assertEqual(next(iter(self.master.games.values())).open_slots, (2,))

    def told(self, road='server', late=False, request='HOST|0|1+1|Told'):
        """What the page is told of players who come after the Start (it asks the host once before a Start alone)."""
        host = self.hosting(self.server(road, late), request)
        self.assertTrue(fakes.wait_for(lambda: self.fields(host).get('can_start') is True, 10), host.state.lines)
        return self.fields(host).get('late_joins')

    def test_the_page_is_told_that_nobody_can_come_later(self):
        self.assertIs(self.told(), False)

    def test_the_page_is_told_so_for_two_players_too(self):
        self.assertIs(self.told(request='HOST|0|2|Told'), False)

    def test_a_server_that_takes_late_players(self):
        self.assertIs(self.told(late=True), True)

    def test_a_game_on_the_hosts_own_line(self):
        self.assertIs(self.told('direct'), True)

    def test_a_host_whose_line_changes_its_address(self):
        job = mock.Mock(config=mock.Mock(), safe_way=lambda: False, second_only=lambda _game: False)
        game = {'line_changes': True, 'master': mock.Mock(last_health={'lane_bytes': 1}), 'network': {'mode': 'relay'}}
        self.assertIs(nethost.HostJob.late_joins(job, game), False)
        self.assertIs(nethost.HostJob.late_joins(job, {**game, 'line_changes': False}), True)

    def test_a_rigs_game_of_one_and_one_still_starts_by_itself(self):
        url = self.server(late=True)
        mine = self.hosting(url, 'HOST|0|1+1|By itself', auto_start=True).take_start(timeout=20)
        self.assertIsNotNone(mine)
        self.assertEqual((mine.clients, mine.open_slots), (2, (2,)))


if __name__ == '__main__':
    unittest.main()
