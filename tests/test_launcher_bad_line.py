"""The session's files over a player's bad line: slow, late, losing packets, cut in the middle. A real server on 127.0.0.1
behind bad_line.Line, the launcher's own client and jobs. The time each case took goes to stderr; TEST_BAD_LINES=all plays
every case of the tables, else the ones that ended a Resync before."""
import hashlib
import os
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
sys.path.insert(0, str(ROOT / 'tests'))

import netplay_fakes as fakes  # noqa: E402
import test_launcher_netplay as flows  # noqa: E402
import test_launcher_upload_ahead as ahead  # noqa: E402
from bad_line import Line  # noqa: E402
from lockstep.launcher import masterclient, nethost, netjoin, netkit, netplay  # noqa: E402
from lockstep.master import server  # noqa: E402
from master_support import MasterCase, MasterLimits, RELEASE, free_relay_ports  # noqa: E402

MBIT = 1_000_000 / 8
SAVE = 8 << 20
ALL = os.environ.get('TEST_BAD_LINES') == 'all'
# (seconds without the line, the connections of before never speak again)
CUTS = [(1, False), (5, False), (15, False), (30, False), (1, True), (5, True), (30, True)] if ALL else [(5, True), (30, True)]


def said(*words):
    print('\n  ' + ' '.join(str(word) for word in words), file=sys.stderr, end='')


def scissors(way, direction, bytes_through, seconds, dead):
    def cut():
        while way.carried[direction] < bytes_through and not way.ended.is_set():
            time.sleep(0.01)
        way.cut(seconds, dead)
    threading.Thread(target=cut, daemon=True).start()


def without_its_tests(case):
    """A copy of a test case with its helpers and none of its tests."""
    return type(case.__name__, (case,), {name: None for name in dir(case) if name.startswith('test')})


class SlowUpload(MasterCase):
    def send(self, size, timeout=10, **line):
        """(seconds, the line, what the host's log says) of a save of `size` bytes sent the way the host's launcher sends it."""
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        save, log = Path(folder.name) / 'save', []
        save.write_bytes(os.urandom(size))
        sha = hashlib.sha256(save.read_bytes()).hexdigest()
        job = nethost.HostJob.__new__(nethost.HostJob)
        job.flow, job.check = types.SimpleNamespace(log=log.append, net={'masterclient': masterclient}), lambda: None
        with Line(self.port, **line) as way:
            client = masterclient.MasterClient(f'http://127.0.0.1:{way.port}', timeout=timeout)
            game = client.create_game('Slow', False, RELEASE, 2, sha)
            began = time.monotonic()
            job.send_file(client, game, netkit.SESSION_SAVE, save, (masterclient.MasterError,))
            took = time.monotonic() - began
        with self.master.lock:
            stored = self.master.games[game['game_id']].files[netkit.SESSION_SAVE]
        self.assertEqual((stored.size, stored.sha256), (size, sha))
        return took, way, log

    def test_a_slow_line_sends_the_save_once(self):
        """The last 4 MiB lie in the PC's own send buffer when the launcher has handed everything over: at 1 Mbit/s they need
        33 s more, and the launcher gave the server 10 s for its answer."""
        for size, line in ([(6 << 20, {'up': 1 * MBIT}), (6 << 20, {'up': 5 * MBIT}), (6 << 20, {'up': 5 * MBIT, 'delay': 0.15, 'jitter': 0.1}),
                            (6 << 20, {'up': 5 * MBIT, 'delay': 0.05, 'loss': 0.05})] if ALL else [(6 << 20, {'up': 1.5 * MBIT, 'delay': 0.05})]):
            with self.subTest(**line):
                took, way, log = self.send(size, **line)
                said(f'upload {size >> 20} MB', line, f'{took:.1f} s, {way.carried["up"] / size:.2f} times the save')
                self.assertEqual(log, [])
                self.assertLess(way.carried['up'], 1.05 * size)

    def test_a_box_that_takes_the_save_at_once_and_lets_it_out_slowly(self):
        """A player's PC, 26 Dec: 15.9 MB handed over in a second, whole at the server after 43 s. The launcher had given the
        first try up after 11 s, and its own second copy kept the server busy until the round was given up.
        The launcher waits for the answer as much longer as the handing over took (drain_s, tested below). On Windows the box
        here takes some seconds for it, so the answer came within that wait and the way tried here was never gone: without it."""
        for size, seconds, stall in [(6 << 20, 12, 3), *([(15 << 20, 43, 30)] if ALL else [])]:
            with self.subTest(seconds=seconds), mock.patch.object(masterclient, 'SEND_STALL_S', stall), \
                    mock.patch.object(masterclient, 'drain_s', lambda *_: 0.0):
                took, way, log = self.send(size, timeout=min(stall, 10), up=size / seconds, delay=0.1, held=64 << 20)
                said(f'upload {size >> 20} MB, taken at once, there after {seconds} s:', f'{took:.1f} s, {way.carried["up"] / size:.2f} times the save')
                self.assertLess(way.carried['up'], 1.05 * size)
                self.assertLess(took, seconds + 15)
                self.assertTrue([row for row in log if 'still receiving' in row] and [row for row in log if 'taken as sent' in row], log)

    def test_an_older_save_that_stands_there_is_not_taken_for_this_one(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        old, new = (Path(folder.name) / name for name in ('old', 'new'))
        old.write_bytes(b'a' * 1000)
        new.write_bytes(b'b' * 1000)
        client = masterclient.MasterClient(f'http://127.0.0.1:{self.port}')
        game = client.create_game('Old', False, RELEASE, 2, hashlib.sha256(b'b' * 1000).hexdigest())
        ask = (game['game_id'], game['secret'], netkit.SESSION_SAVE), (game['game_id'], game['host_ticket'], netkit.SESSION_SAVE)
        self.assertFalse(client.stands(*ask[1], old))
        client.upload(*ask[0], old)
        self.assertEqual((client.stands(*ask[1], old), client.stands(*ask[1], new), client.receiving(*ask[0])), (True, False, False))
        with self.master.lock:
            self.master.games[game['game_id']].uploading.add(netkit.SESSION_SAVE)
        self.assertTrue(client.receiving(*ask[0]))
        self.assertTrue(client.stands(*ask[1], old))   # the question left nothing there

    def test_the_wait_for_the_answer(self):
        """What is waited beside the usual 10 s."""
        self.assertLess(masterclient.drain_s(2000, 0.1), 0.2)                               # a question
        self.assertLess(masterclient.drain_s(21 << 20, 3.6), 2)                             # a save on a usual line
        self.assertGreater(masterclient.drain_s(21 << 20, 17 * (1 << 20) / MBIT), 34)       # at 1 Mbit/s
        self.assertLess(masterclient.drain_s(21 << 20, 17 * (1 << 20) / MBIT), 80)
        self.assertEqual(masterclient.drain_s(21 << 20, 17 * (1 << 20) / (MBIT / 4)), 120)  # at a quarter of that: with the 30 s before it enough
        self.assertEqual(masterclient.drain_s(21 << 20, 9999), 120)                         # a line that crawled and died: not for nine minutes
        self.assertGreater(masterclient.drain_s(3 << 20, 0.01), 26)                         # all in the buffer at once: not known
        self.assertLess(masterclient.drain_s(4 << 20, 0.01), 70)                            # nor for minutes, should the line be dead


class HostsLine(without_its_tests(ahead.HostSide)):
    def test_the_line_is_cut_in_the_middle_of_the_upload(self):
        self.files = fakes.make_session(self.root / 'large', save=os.urandom(SAVE))
        port = self.port
        for seconds, dead in CUTS:
            with self.subTest(seconds=seconds, dead=dead), Line(port, up=16 * MBIT, down=50 * MBIT, delay=0.03) as way:
                self.port, self.logs_here = way.port, []
                scissors(way, 'up', SAVE // 2, seconds, dead)
                began = time.monotonic()
                _, pre = self.ahead()
                self.assertTrue(pre.done.wait(150), self.logs_here)
                took = time.monotonic() - began
                said(f'upload cut for {seconds} s', 'for good' if dead else 'then goes on', f': {"ahead" if pre.ok else "NOT AHEAD"} after {took:.1f} s,',
                     f'{way.carried["up"] / SAVE:.2f} times the save')
                self.assertTrue(pre.ok, self.logs_here)
                with self.server_lock():
                    self.assertEqual(self.master.games[pre.game['game_id']].files[netkit.SESSION_SAVE].sha256, self.files.sha256)
                nethost.cancel_pre_upload(self.logs_here.append)
                pre.cancel()

    def server_lock(self):
        return self.master.lock


class FriendsLine(without_its_tests(ahead.JoinerSide)):
    def test_the_line_is_cut_in_the_middle_of_the_download(self):
        self.files = fakes.make_session(self.root / 'large', save=os.urandom(SAVE))
        for seconds, dead in CUTS:
            with self.subTest(seconds=seconds, dead=dead), Line(self.server.port, up=16 * MBIT, down=16 * MBIT, delay=0.03) as way:
                game = self.make(self.old)
                self.send(game)
                scissors(way, 'down', SAVE // 2, seconds, dead)
                net = ahead.netplay.Network(masterclient=masterclient, nat=fakes.FakeNat(), netifs=fakes.FakeNetifs([]), landisco=fakes.FakeLandisco())
                flow = self.flow(f'friend-{seconds}-{dead}', net, master_url=f'http://127.0.0.1:{way.port}')
                flow.config.rejoin = {'role': 'join', 'game_id': self.old['game_id'], 'slot': 2, 'save_sha256': 'e' * 64}
                began = time.monotonic()
                flow.request('JOINCODE|' + self.old['code'])
                fakes.wait_for(lambda: self.ready_in(game) or flow.state.phase == 'error', 150)
                took, there = time.monotonic() - began, self.ready_in(game)
                said(f'download cut for {seconds} s', 'for good' if dead else 'then goes on', f': {"ready" if there else "OUT"} after {took:.1f} s,',
                     f'{way.carried["down"] / SAVE:.2f} times the save')
                flow.cancel()
                self.client.delete(game['game_id'], game['secret'])
                self.assertTrue(there, (flow.state.phase, flow.state.lines, flow.logs[-8:]))


class APlaceLost(unittest.TestCase):
    """A joiner whose ticket the server refuses is asked in again only when his line was gone long enough for that."""
    def refused(self, beats, status=403, interval=6):
        """place_lost after `beats`: what the server answers to each beat, and how long that took."""
        now = [1000.0]
        with mock.patch.object(netplay.time, 'monotonic', lambda: now[0]):
            beat = netplay.Heartbeat.__new__(netplay.Heartbeat)
            beat.client, beat.game_id, beat.auth, beat.log = types.SimpleNamespace(heartbeat=lambda *_, **__: answer()), 'g', 't', lambda _: None
            beat.errors, beat.state, beat.beats, beat.late, beat.answered = (masterclient.MasterError,), lambda: ('lobby', 0), 0, 0.0, now[0]
            beat.interval, left = interval, list(beats)

            def answer():
                status, seconds = left.pop(0)
                now[0] += seconds
                if status != 200:
                    raise masterclient.MasterError('unreachable' if not status else 'forbidden', 'no', status)

            def turn():
                now[0] += interval
                return bool(left)
            beat.turn = turn
            beat.run()
            job = netjoin.JoinJob.__new__(netjoin.JoinJob)
            job.joining = {'heartbeat': beat}
            return job.place_lost(masterclient.MasterError('forbidden', 'no', status))

    def test_only_after_a_silence(self):
        self.assertTrue(self.refused([(200, 0.1), (0, 10), (0, 10), (403, 0.1)]))
        self.assertTrue(self.refused([(200, 0.1), (0, 10), (0, 10)]))
        self.assertFalse(self.refused([(200, 0.1)] * 5 + [(403, 0.1)] * 5))     # the host removed him: always answered
        self.assertFalse(self.refused([(200, 0.1), (0, 10), (0, 10), (200, 0.1), (403, 0.1)]))   # he was back before that
        self.assertFalse(self.refused([(200, 0.1), (0, 10), (0, 10)], status=404))   # the game is gone

    def test_no_game_no_beat(self):
        job = netjoin.JoinJob.__new__(netjoin.JoinJob)
        self.assertFalse(job.place_lost(masterclient.MasterError('forbidden', 'no', 403)))


class RemovedAfterASilence(flows.FlowCase):
    """The host's Remove while the friend's save still comes down, some time after that friend's line was gone and came back: he
    stays out (28 Dec: the launchers' own flows at a real server). The one whose place the server freed asks again by himself."""
    def test_he_stays_out(self):
        # (a cut of 9 s is enough here; the save is at the server before the lobby is up, as behind a Resync)
        with tempfile.TemporaryDirectory() as tmp, mock.patch.object(netjoin, 'PLACE_LOST_S', 3), \
                mock.patch.dict(os.environ, {nethost.LOBBY_FIRST_ENV: '0'}):
            master = server.Master(server.MasterOptions(bind='127.0.0.1', http_port=0, echo_port=0, relay_ports=free_relay_ports(),
                                                        data=Path(tmp) / 'data', limits=MasterLimits()), log=lambda line: None).start()
            try:
                def real():
                    net = fakes.network(nat=fakes.FakeNat(reachable=False))
                    net.modules['masterclient'] = masterclient
                    return net
                host = self.flow('host', real(), master_url=f'http://127.0.0.1:{master.http_port}', auto_start=False,
                                 host_files=fakes.make_session(self.root / 'large', save=os.urandom(SAVE)))
                host.request('HOST|0|2|x')
                self.wait_phase(host, 'hosting', 30)
                game = next(iter(master.games.values()))
                with Line(master.http_port, up=2 * MBIT, down=MBIT, delay=0.03) as way:   # 8 MB in 67 s
                    friend = self.flow('friend', real(), master_url=f'http://127.0.0.1:{way.port}')
                    friend.request('JOINCODE|' + game.code)
                    self.assertTrue(fakes.wait_for(lambda: way.carried['down'] > SAVE // 16, 30), friend.logs[-6:])
                    beat = friend.job.joining['heartbeat']
                    way.cut(9)
                    self.assertTrue(fakes.wait_for(lambda: beat.overdue() > 3, 20))
                    beats = beat.beats
                    self.assertTrue(fakes.wait_for(lambda: beat.beats >= beats + 2, 40), friend.logs[-6:])   # he is back, his place is his
                    self.assertIn(2, game.players)
                    host.request('KICK|2')
                    self.assertTrue(fakes.wait_for(lambda: 2 not in game.players, 10), host.logs[-6:])
                    way.rate['down'] = None     # the rest of the save in no time
                    out = fakes.wait_for(lambda: friend.state.phase == 'error' or 2 in game.players, 60)
                    said('removed after a silence:', friend.state.phase, *friend.state.lines)
                    self.assertTrue(out, friend.logs[-6:])
                    time.sleep(1)
                    self.assertFalse([line for line in friend.logs if 'joined again' in line])
                    self.assertEqual((friend.state.phase, 2 in game.players), ('error', False), friend.logs[-6:])
            finally:
                for flow in self.flows:
                    flow.cancel()
                master.close()


class WaitingForTheHostsPack(flows.FlowCase):
    """28 Dec, a player's report: a friend waited three minutes in the lobby while the host made a modded game, and the server
    let him go the second it was there: his launcher, ready, spoke every 30 s only, and the upload takes the ready back. The
    launcher's own flow at a real server, its times shortened: 5 s without a word instead of 18. His line is slow, so that the
    server, which looks every second, is there before his next word."""
    def test_he_is_there_when_it_comes_and_while_it_is_sent_again(self):
        with tempfile.TemporaryDirectory() as tmp, mock.patch.object(netjoin, 'JOIN_BEAT_S', 1), \
                mock.patch.object(server, 'JOINING_IDLE_MIN_S', 5):
            master = server.Master(server.MasterOptions(bind='127.0.0.1', http_port=0, echo_port=0, relay_ports=free_relay_ports(),
                                                        data=Path(tmp) / 'data', limits=MasterLimits()), log=lambda line: None).start()
            try:
                net = fakes.network(nat=fakes.FakeNat(reachable=False))
                net.modules['masterclient'] = masterclient
                way = Line(master.http_port, delay=0.35)
                self.addCleanup(way.__exit__, None, None, None)
                friend = self.flow('friend', net, master_url=f'http://127.0.0.1:{way.port}')
                host = masterclient.MasterClient(f'http://127.0.0.1:{master.http_port}')
                made = host.create_game('x', False, friend.config.release, 2, want='relay', session_pending=True,
                                        manifest={'players_max': 2, 'open_slots': []})
                game = master.games[made['game_id']]

                def send(name, pause):
                    files = fakes.make_session(self.root / name, 2, save=os.urandom(2000))
                    for name, path in netkit.upload_files(files, self.root / (name + '-up')).items():
                        host.upload(made['game_id'], made['secret'], name, path)
                        time.sleep(pause if name == netkit.SESSION_JSON else 0)
                    return files.sha256

                def has(sha):
                    return (2 in game.players and game.players[2].ready and friend.job.joining
                            and friend.job.joining.get('save_listed') == sha)
                friend.request('JOINCODE|' + made['code'])
                self.wait_phase(friend, 'waiting', 30)
                ticket = game.players[2].ticket
                time.sleep(9)                             # the host's game is being made
                sha = send('first', 0)
                self.assertTrue(fakes.wait_for(lambda: has(sha), 30), ('the first upload', 2 in game.players, friend.logs[-5:]))
                time.sleep(9)
                sha = send('again', 8)                    # the players' own starts: sent once more, the save takes its time
                self.assertTrue(fakes.wait_for(lambda: has(sha), 30), ('sent again', 2 in game.players, friend.logs[-5:]))
                self.assertEqual(game.players[2].ticket, ticket)     # never let go and asked in again
                self.assertEqual(friend.job.joining['heartbeat'].interval, 1)
            finally:
                for flow in self.flows:
                    flow.cancel()
                master.close()


if __name__ == '__main__':
    unittest.main()
