"""A join whose question to the master gets no answer in time asks again before it gives up (Job.ask_patiently)."""
import socket
import sys
import threading
import time
import unittest
from pathlib import Path
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'src'))
sys.path.insert(0, str(Path(__file__).resolve().parent))
from lockstep.launcher import masterclient, netplay  # noqa: E402
import netplay_fake_master  # noqa: E402
import netplay_fakes as fakes  # noqa: E402
import test_launcher_netplay as rig  # noqa: E402


class JoinAsksAgain(rig.FlowCase):
    def setUp(self):
        super().setUp()
        gap = mock.patch.object(netplay, 'MASTER_ASK_GAP_S', 0.05)
        gap.start()
        self.addCleanup(gap.stop)

    def hosted(self):
        master = fakes.FakeMaster()
        host = self.flow('host', fakes.network(master, fakes.FakeNat(map_ok=False, reachable=False)),
                         host_files=self.session_files(2))
        host.request('HOST|0|2|')
        self.wait_phase(host, 'hosting')
        joiner = self.flow('joiner', fakes.network(master))
        joiner.shown = []
        whole = joiner.state.set
        joiner.state.set = lambda phase, lines=(), **fields: (joiner.shown.append((phase, tuple(lines))),
                                                              whole(phase, lines, **fields))[1]
        master.calls.clear()
        return master, host, joiner

    def survives(self, question):
        master, _host, joiner = self.hosted()
        master.lost[question] = 2
        joiner.request('JOINCODE|k7qx3fna')
        theirs = joiner.take_start(timeout=20)
        self.assertIsNotNone(theirs, (joiner.state.lines, joiner.logs[-6:]))
        self.assertEqual(theirs.slot, 2)
        self.assertGreaterEqual(len(master.called(question)), 3)
        asked = [lines for phase, lines in joiner.shown if phase == 'joining' and 'asking again' in lines[0]]
        self.assertEqual([lines[1] for lines in asked], ['Try 2 of 3. Cancel stops it.', 'Try 3 of 3. Cancel stops it.'])
        game = next(iter(master.games.values()))
        self.assertEqual([row['slot'] for row in game['players']], [1, 2])   # one place, however often it was asked
        return master

    def test_the_first_question_survives_two_lost_answers(self):
        self.survives('health')

    def test_the_code_survives_two_lost_answers(self):
        self.survives('code')

    def test_the_join_survives_two_lost_answers_with_one_place(self):
        self.assertEqual(self.survives('join').retaken, [2, 2])

    def test_three_lost_answers_end_the_join_and_say_why(self):
        master, _host, joiner = self.hosted()
        master.lost['code'] = 9
        joiner.request('JOINCODE|k7qx3fna')
        self.wait_phase(joiner, 'error')
        self.assertEqual(joiner.state.lines[0], 'The master server does not answer:')
        self.assertEqual(len(master.called('code')), 3)
        self.assertEqual(master.called('join'), [])

    def test_an_answer_that_refuses_is_not_asked_again(self):
        master, _host, joiner = self.hosted()
        joiner.request('JOINCODE|m8rt5hjk')
        self.wait_phase(joiner, 'error')
        self.assertEqual(joiner.state.lines[0], 'The master server does not know this game:')
        self.assertEqual(len(master.called('code')), 1)

    def test_a_join_into_a_running_game_is_asked_once(self):
        """There the master need not take the second as the same one: a slot played before would be taken twice."""
        master, _host, joiner = self.hosted()
        with mock.patch.object(master, 'info', side_effect=lambda game: {
                'game_id': game['game_id'], 'name': 'x', 'release': game['release'], 'players_max': 2, 'state': 'started'}):
            master.lost['join'] = 1
            joiner.request('JOINCODE|k7qx3fna')
            self.wait_phase(joiner, 'error')
        self.assertEqual(len(master.called('join')), 1)

    def test_cancel_ends_the_asking_at_once(self):
        master, _host, joiner = self.hosted()
        master.lost['health'] = 9
        with mock.patch.object(netplay, 'MASTER_ASK_GAP_S', 30):
            joiner.request('JOINCODE|k7qx3fna')
            self.assertTrue(fakes.wait_for(lambda: 'asking again' in ' '.join(joiner.state.lines), 10), joiner.state.lines)
            job, began = joiner.job, time.monotonic()
            joiner.request('CANCEL')
            self.wait_phase(joiner, 'idle', 2)
            job.thread.join(5)
        self.assertFalse(job.thread.is_alive())
        self.assertLess(time.monotonic() - began, 5)
        self.assertEqual(len(master.called('health')), 1)


class SwallowedQuestion(unittest.TestCase):
    """A real client and a server behind a line that swallows the first question: the connection opens, nothing comes."""

    def test_the_second_question_is_answered(self):
        server = netplay_fake_master.FakeMaster()
        self.addCleanup(server.close)
        line = socket.create_server(('127.0.0.1', 0))
        self.addCleanup(line.close)
        held = []

        def serve():
            while True:
                try:
                    near, _address = line.accept()
                except OSError:
                    return
                held.append(near)
                if len(held) == 1:
                    continue   # swallowed
                far = socket.create_connection(('127.0.0.1', server.port))
                for source, target in ((near, far), (far, near)):
                    threading.Thread(target=self.pump, args=(source, target), daemon=True).start()
        threading.Thread(target=serve, daemon=True).start()
        self.addCleanup(lambda: [near.close() for near in held])
        client = masterclient.MasterClient(f'http://127.0.0.1:{line.getsockname()[1]}')
        flow = mock.Mock(net={'masterclient': masterclient}, logs=[])
        job = netplay.Job(flow, netplay.Request('JOINCODE', text='k7qx3fna'))
        flow.job = job
        with mock.patch.object(netplay, 'MASTER_ASKS_S', (0.5, 5, 5)), mock.patch.object(netplay, 'MASTER_ASK_GAP_S', 0.05):
            answer = job.ask_patiently(client, client.health)
        self.assertTrue(answer.get('ok'))
        self.assertEqual(len(held), 2)
        self.assertEqual(client.timeout, 10)   # the client's own again
        self.assertIn('asking again', flow.state.set.call_args.args[1][0])

    @staticmethod
    def pump(source, target):
        try:
            while data := source.recv(65536):
                target.sendall(data)
        except OSError:
            pass
        try:
            target.shutdown(socket.SHUT_WR)
        except OSError:
            pass


if __name__ == '__main__':
    unittest.main()
