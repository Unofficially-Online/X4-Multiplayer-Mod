"""The session's files over a player's bad line: slow, late, losing packets. A real server on 127.0.0.1
behind bad_line.Line, the launcher's own client and jobs. The time each case took goes to stderr; TEST_BAD_LINES=all plays
every case of the tables, else the ones that ended a Resync before."""
import hashlib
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
sys.path.insert(0, str(ROOT / 'tests'))

import netplay_fakes as fakes  # noqa: E402
import test_launcher_netplay as flows  # noqa: E402
from bad_line import Line  # noqa: E402
from lockstep.launcher import masterclient, nethost, netjoin, netkit  # noqa: E402
from lockstep.master import server  # noqa: E402
from master_support import MasterCase, MasterLimits, RELEASE, free_relay_ports  # noqa: E402

MBIT = 1_000_000 / 8
ALL = os.environ.get('TEST_BAD_LINES') == 'all'


def said(*words):
    print('\n  ' + ' '.join(str(word) for word in words), file=sys.stderr, end='')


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
        first try up after 11 s, and its own second copy kept the server busy until the round was given up."""
        for size, seconds, stall in [(6 << 20, 12, 3), *([(15 << 20, 43, 30)] if ALL else [])]:
            with self.subTest(seconds=seconds), mock.patch.object(masterclient, 'SEND_STALL_S', stall):
                took, way, log = self.send(size, timeout=min(stall, 10), up=size / seconds, delay=0.1, held=64 << 20)
                said(f'upload {size >> 20} MB, taken at once, there after {seconds} s:', f'{took:.1f} s, {way.carried["up"] / size:.2f} times the save')
                self.assertLess(way.carried['up'], 1.05 * size)
                self.assertLess(took, seconds + 15)
                # (this stand-in lets every connection wait behind the save, the small question too: 'still receiving' is not heard)
                self.assertTrue([row for row in log if 'taken as sent' in row], log)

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
