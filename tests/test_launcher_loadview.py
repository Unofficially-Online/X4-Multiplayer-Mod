"""Every player's load, shown to every player (src/lockstep/launcher/loadview.py, loadui-1): synthetic tests of the
phases from the real X4 / relay log formats, the steps a launcher tells the lobby server, the host's lobby TCP answer,
the progress window's file and its drawing. No X4, no launcher, no server."""
import socket
import sys
import tempfile
import threading
import time
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'src'))
sys.path.insert(0, str(ROOT / 'tests'))
from lockstep.launcher import loadtime, loadview, netlan, netplay, progress, progresswin  # noqa: E402

FIRST = "[Init   ] 0.00 Loading saved game 'save_009', first pass"
SECOND = "[Init   ] 59.70 Loading saved game 'save_009', second pass"
GATE_ROW = '[X4LAN] NATIVE_GATE NAV_OCTREE tick=1 builds=3 build_us=31429260'
IN_GAME = '[X4LAN] NATIVE_GATE PILOT_INPUTS tick=46 slot=1'


class Clock:
    def __init__(self, now=1_800_000_000.0):
        self.now = now

    def __call__(self):
        return self.now


def coded(phase, in_s, load_s, age=0):
    return dict(loadview.step_for(phase, in_s, load_s), age_s=age)


def answer(*rows, load_steps=False):
    out = {'players': [dict(slot=slot, **({'step': step} if step else {}), **extra) for slot, step, extra in rows]}
    if load_steps:
        out['load_steps'] = True
    return out


class Steps(unittest.TestCase):
    def test_a_phase_fits_the_servers_step_and_comes_back(self):
        for phase in loadview.PHASES:
            step = loadview.step_for(phase, 12.7, 130)
            self.assertIn(step['what'], netplay.STEPS)
            self.assertLessEqual(len(step['why']), netplay.STEP_WHY_MAX)
            self.assertTrue(0 <= step['done'] <= 1)
            self.assertEqual(netplay.clean_step(step), step)          # what a server / LAN host keeps of it
            self.assertEqual(loadview.parse_step(step), (phase, 12, 130, True))
        self.assertEqual(loadview.step_for('menu', 3, -1)['why'], 'lv1 menu 3 -1')

    def test_older_steps_say_a_phase_without_time(self):
        self.assertEqual(loadview.parse_step({'what': 'x4'}), ('x4', 0, None, False))
        self.assertEqual(loadview.parse_step({'what': 'ready', 'age_s': 300}), ('menu', 0, None, False))
        self.assertIsNone(loadview.parse_step({'what': 'error', 'why': 'lv1 nonsense 1 2'}))
        self.assertIsNone(loadview.parse_step('x'))


class ThreePlayers(unittest.TestCase):
    """The host (this PC, slot 1) and two joiners at different phases; one goes silent; the list clears at the first
    steps."""

    def setUp(self):
        self.clock = Clock()
        self.board = loadview.Board(1, 3, arm_at=self.clock.now, clock=self.clock)
        self.board.names([{'slot': 1, 'name': 'Host', 'host': True}, {'slot': 2, 'name': 'Quick'},
                          {'slot': 3, 'name': 'Slow'}])

    def rows(self):
        return {row['slot']: row for row in self.board.view()['rows']}

    def test_phases_ticks_and_the_slowest_named(self):
        self.assertEqual(self.rows()[1]['phase'], 'menu')
        self.assertEqual(self.rows()[2]['state'], 'unknown')        # nothing heard yet
        self.clock.now += 1
        self.board.client_line(FIRST)
        self.clock.now += 50
        self.board.client_line(SECOND)
        self.board.take_master(answer((2, coded('prep', 5, 50, age=1), {}), (3, coded('read', 49, 50, age=1), {})),
                               self.clock.now)
        rows = self.rows()
        self.assertEqual([rows[k]['phase'] for k in (1, 2, 3)], ['build', 'prep', 'read'])
        self.assertEqual(rows[3]['time'], '0:50 in this step')
        self.assertTrue(rows[3]['share'] < rows[1]['share'] < rows[2]['share'] < 0.98, rows)
        self.assertTrue(rows[3]['left'] > rows[1]['left'] > rows[2]['left'] > 0, rows)
        head = self.board.view()['head']
        self.assertTrue(head.startswith('Waiting for Slow: loading the saved game (reading, 1 of 2)'), head)
        self.assertIn('0:51 so far', head)
        self.assertTrue(rows[1]['you'] and rows[1]['name'] == 'You')

    def test_whom_everyone_waits_for_in_words(self):
        """28 Dec: 'Waiting for You, B: the load has not begun on that PC yet' stood in both windows."""
        def head(own, *others):
            board = loadview.Board(1, 1 + len(others), arm_at=self.clock.now, clock=self.clock)
            board.names([{'slot': k, 'name': n} for k, n in enumerate('ABCD'[:1 + len(others)], 1)])
            board.own(own)
            board.take_master(answer(*((k, coded(p, 0, 0), {}) for k, p in enumerate(others, 2))), self.clock.now)
            return board.view()['head'].split(', 0:0')[0]
        self.assertEqual(head('menu', 'menu'), 'Waiting for you and B: the load has not begun on these PCs yet')
        self.assertEqual(head('menu', 'menu', 'menu'), 'Waiting for you, B and C: the load has not begun on these PCs yet')
        self.assertEqual(head('read', 'menu'), 'Waiting for B: the load has not begun on that PC yet')
        self.assertEqual(head('read', 'menu', 'menu'), 'Waiting for B and C: the load has not begun on these PCs yet')
        self.assertEqual(head('build', 'build'), 'Waiting for you and B: loading the saved game (building the world, 2 of 2)')
        self.assertEqual(head('menu', 'read'), 'Waiting for you: the load has not begun on your PC yet')
        self.assertEqual(head('read', 'build'), 'Waiting for you: your PC is loading the saved game (reading, 1 of 2)')
        self.assertEqual(head('menu', 'ready'), 'Everyone else is further: the load has not begun on your PC yet')
        self.assertEqual(head('build', 'ready'),
                         'Everyone else is further: your PC is loading the saved game (building the world, 2 of 2)')

    def test_the_relay_says_who_is_loaded_and_the_load_time(self):
        self.clock.now += 70
        self.board.take_master(answer((2, coded('prep', 5, 70), {}), (3, coded('build', 9, 70), {})), self.clock.now)
        self.board.relay_line('NATIVE_GATE STALL slot=3 tick=0 waited_ms=1006 at=x')
        rows = self.rows()
        self.assertEqual([rows[k]['state'] for k in (1, 2, 3)], ['ready', 'ready', 'loading'])
        self.assertEqual(rows[2]['time'], 'loaded in 1:10')
        self.assertEqual((rows[1]['share'], rows[1]['left']), (1.0, 0.0))
        self.board.relay_line('NATIVE_GATE STALL slot=1 tick=139 waited_ms=1006')   # a later stall: not the load's
        self.assertEqual(self.rows()[1]['state'], 'ready')

    def test_two_late_players_stay_late_until_each_one_arrives(self):
        """14 Dec (load99-1): the relay wrote one STALL row for each of two late joiners; the first row alone made the
        other one 'ready', the second the first, and the head said everyone was loaded for 3 minutes."""
        self.clock.now += 70
        self.board.take_master(answer((2, coded('build', 9, 70), {}), (3, coded('build', 9, 70), {})), self.clock.now)
        self.board.relay_line('NATIVE_GATE STALL slot=2 tick=0 waited_ms=1014 at=x')
        self.board.relay_line('NATIVE_GATE STALL slot=3 tick=0 waited_ms=1014 at=x')
        rows = self.rows()
        self.assertEqual([rows[k]['state'] for k in (1, 2, 3)], ['ready', 'loading', 'loading'])
        self.assertEqual(rows[2]['label'], loadview.LABELS['build'])
        self.assertLess(rows[2]['share'], 0.98)                    # not full because the first row took it for loaded
        self.assertTrue(self.board.view()['head'].startswith('Waiting for Quick and Slow: '), self.board.view()['head'])
        self.clock.now += 90
        self.board.take_master(answer((3, coded('build', 99, 160, age=1), {})), self.clock.now)   # still speaks
        self.board.relay_line('NATIVE_GATE STALL_END slot=2 tick=0 at=x')
        rows = self.rows()
        self.assertEqual([rows[k]['state'] for k in (1, 2, 3)], ['ready', 'ready', 'loading'])
        self.assertTrue(self.board.view()['head'].startswith('Waiting for Slow: '))
        self.board.relay_line('NATIVE_GATE STALL_END slot=3 tick=0 at=x')
        self.assertEqual(self.board.view()['head'], 'Everyone is loaded: the game starts in a moment.')

    def test_a_silent_launcher_is_marked_with_since_when(self):
        self.board.take_master(answer((2, coded('build', 3, 40), {}), (3, coded('read', 39, 40), {})), self.clock.now)
        self.clock.now += loadview.SILENT_S - 1
        self.board.take_master(answer((2, coded('prep', 2, 59), {}), (3, coded('read', 39, 40, age=19), {})),
                               self.clock.now)
        self.assertEqual(self.rows()[3]['state'], 'loading')
        self.clock.now += 5
        rows = self.rows()
        self.assertEqual(rows[3]['state'], 'silent')
        self.assertIn('silent since', rows[3]['time'])
        self.assertEqual(rows[2]['state'], 'loading')             # spoke 5 s ago
        self.assertEqual(self.board.view()['head'], 'Waiting for Slow: no word from its launcher for a while.')
        # it speaks again: no longer silent
        self.board.take_master(answer((3, coded('build', 1, 65), {})), self.clock.now)
        self.assertEqual(self.rows()[3]['state'], 'loading')

    def test_a_silent_players_bar_stands_and_goes_on_when_it_speaks(self):
        self.clock.now += 20
        self.board.take_master(answer((3, coded('read', 5, 20), {})), self.clock.now)
        moving = []
        for _ in range(60):
            self.clock.now += 1
            moving.append(self.rows()[3]['share'])
        self.assertEqual(moving, sorted(moving))
        self.assertGreater(moving[15], moving[0])
        self.assertEqual(moving[int(loadview.SILENT_S) + 1], moving[-1])
        self.board.take_master(answer((3, coded('build', 10, 80), {})), self.clock.now)
        self.clock.now += 1
        self.assertGreater(self.rows()[3]['share'], moving[-1])

    def test_each_launcher_tells_its_own_share_and_an_older_one_is_taken_at_its_pace(self):
        slow = loadview.Board(2, 3, arm_at=self.clock.now, clock=self.clock,
                              times={'menu': 40, 'read': 60, 'build': 180, 'prep': 20})   # that PC knows itself
        self.clock.now += 40
        slow.client_line(FIRST)
        self.clock.now += 20
        step = slow.own_step()
        self.assertEqual(step, netplay.clean_step(step))
        self.assertEqual(step['done'], 0.2)
        self.board.take_master(answer((2, dict(step, age_s=0), {}), (3, coded('read', 20, 60), {})), self.clock.now)
        rows = self.rows()
        self.assertAlmostEqual(rows[2]['left'], 240, delta=1)     # 60 s of its own 300
        self.assertLess(rows[3]['left'], 150)                     # an older launcher: this PC's times, half again as slow
        self.assertEqual(rows[2]['share'], 0.2)
        self.assertIsNone(loadview.told_share(coded('read', 20, 60), 'read'))
        for phase in loadtime.PARTS:                               # never taken for an older launcher's count
            for share in (0.0, 0.25, 0.5, 0.75, 1.0):
                told = loadview.step_for(phase, 1, 9, share)
                self.assertAlmostEqual(loadview.told_share(told, phase), share, delta=0.0021)
                self.assertEqual(loadview.parse_step(told), (phase, 1, 9, True))
        joiner = loadview.Board(3, 3, arm_at=self.board.arm_at, clock=self.clock)
        joiner.take_rows(self.board.export(), self.clock.now)      # the host's lobby passes it on
        self.assertAlmostEqual({row['slot']: row for row in joiner.view()['rows']}[2]['left'], 240, delta=2)

    def test_an_old_ready_step_is_no_sign_of_life(self):
        """Before the load a joiner said 'ready' once (its age grows): at the menu, never 'silent' for that."""
        self.board.take_master(answer((2, {'what': 'ready', 'age_s': 400}, {})), self.clock.now)
        self.clock.now += 60
        row = self.rows()[2]
        self.assertEqual((row['phase'], row['state']), ('menu', 'loading'))

    def test_the_list_clears_at_the_first_steps(self):
        self.board.client_line(FIRST)
        self.board.client_line(SECOND)
        self.board.client_line(GATE_ROW)
        self.assertEqual(self.rows()[1]['phase'], 'prep')
        self.board.client_line(IN_GAME)
        self.assertIsNone(self.board.view())
        board = loadview.Board(2, 3, arm_at=self.clock.now, clock=self.clock)
        board.relay_line('NATIVE_GATE tick=60 failure=none done=False')
        self.assertIsNone(board.view())

    def test_a_gate_row_before_the_second_pass_is_not_preparing(self):
        self.board.client_line('[X4LAN] NATIVE_GATE SESSION_WATCH host_seen slot=2 host=1 tick=1')
        self.assertEqual(self.rows()[1]['phase'], 'menu')

    def test_the_host_without_a_server_that_passes_its_step(self):
        board = loadview.Board(2, 3, arm_at=self.clock.now, clock=self.clock)
        board.take_master(answer((1, None, {'host': True, 'name': 'Host'}), (3, coded('read', 2, 2), {})), self.clock.now)
        host = {row['slot']: row for row in board.view()['rows']}[1]
        self.assertEqual(host['state'], 'unknown')
        self.assertIn("does not pass on the host's progress", host['label'])
        board.take_master(answer((1, coded('build', 1, 30), {'host': True}), load_steps=True), self.clock.now)
        self.assertEqual({row['slot']: row for row in board.view()['rows']}[1]['phase'], 'build')

    def test_older_news_does_not_win(self):
        self.board.take_master(answer((2, coded('prep', 1, 60, age=0), {})), self.clock.now)
        self.board.take_rows([{'slot': 2, 'step': loadview.step_for('read', 1, 30), 'quiet_s': 30}], self.clock.now)
        self.assertEqual(self.rows()[2]['phase'], 'prep')

    def test_export_and_take_rows_agree(self):
        self.clock.now += 80
        self.board.take_master(answer((2, coded('prep', 5, 80), {}), (3, coded('build', 9, 80), {})), self.clock.now)
        self.board.relay_line('NATIVE_GATE STALL slot=3 tick=0 waited_ms=1006')
        joiner = loadview.Board(3, 3, arm_at=self.board.arm_at, clock=self.clock)
        self.clock.now += 3
        joiner.take_rows(self.board.export(), self.clock.now)
        rows = {row['slot']: row for row in joiner.view()['rows']}
        self.assertEqual((rows[1]['name'], rows[1]['host'], rows[1]['state'], rows[1]['time']),
                         ('Host', True, 'ready', 'loaded in 1:20'))
        self.assertEqual(rows[3]['you'], True)                     # its own row stays its own
        self.assertEqual(rows[3]['phase'], 'menu')


class ShareTests(unittest.TestCase):
    def test_the_phase_is_told_at_once_and_again_every_refresh(self):
        clock = Clock()
        sent = []
        loadview.begin(2, 2, arm_at=clock.now, clock=clock)
        try:
            share = loadview.Share(send=sent.append, clock=clock, log=lambda text: None)
            share.tick()
            clock.now += 1
            share.tick()
            self.assertEqual(len(sent), 1)
            loadview.client_line(1, FIRST)
            share.tick()
            self.assertEqual([loadview.parse_step(step)[0] for step in sent], ['menu', 'read'])
            clock.now += loadview.REFRESH_S
            share.tick()
            self.assertEqual(len(sent), 3)
            loadview.client_line(1, IN_GAME)
            clock.now += loadview.REFRESH_S
            share.tick()
            self.assertEqual(len(sent), 3)                          # the game runs: nothing more
        finally:
            loadview.end()

    def gone(self, answers, unknown=False, ask=None, joiner=True, seconds=60, lan=False):
        """A friend's load in which the host goes: (share, the board's head line, the log)."""
        clock, logs = Clock(), []

        class Watch:
            def latest(self):
                return answers[-1]

            def gone(self):
                return unknown
        board = loadview.begin(2, 3, arm_at=clock.now, clock=clock)
        try:
            share = loadview.Share(watch=None if lan else Watch(), ask=ask, clock=clock, log=logs.append, joiner=joiner)
            loadview.client_line(1, FIRST)
            for _ in range(seconds):
                clock.now += 1
                share.tick([{'slot': 1, 'name': 'Anna', 'host': True}, {'slot': 2, 'name': 'Ben'}])
                if share.asking is not None:
                    share.asking.join(5)
            return share, board.view()['head'], logs
        finally:
            loadview.end()

    def test_a_host_who_leaves_while_a_friend_loads_is_said_to_him(self):
        """28 Dec, a player's game: the host left 57 s into the load, and the friend, who closed the window that stood
        still, read "X4's window was closed on this PC"."""
        share, head, logs = self.gone([{'state': 'ended', 'players': []}])
        self.assertEqual(share.host_gone, 'left')
        self.assertTrue(head.startswith('The host left the game, or ended it.'), head)
        self.assertEqual(len([line for line in logs if 'while this PC still loads' in line]), 1)       # said once
        share, head, _logs = self.gone([{'state': 'started', 'players': []}])
        self.assertIsNone(share.host_gone)
        self.assertNotIn('left', head)
        share, _head, _logs = self.gone([{'state': 'ended', 'players': []}], joiner=False)               # the host's own board
        self.assertIsNone(share.host_gone)

    def test_a_server_that_forgot_the_game_is_no_host_who_left(self):
        """The lobby server was started again: it knows no such game, and the host's own lobby still answers."""
        share, _head, _logs = self.gone([{'state': 'started'}], unknown=True, ask=lambda step: [])
        self.assertIsNone(share.host_gone)
        share, _head, _logs = self.gone([{'state': 'started'}], unknown=True, ask=lambda step: None)
        self.assertEqual(share.host_gone, 'left')
        share, _head, _logs = self.gone([None], unknown=True)                                           # through the server's relay
        self.assertEqual(share.host_gone, 'left')

    def test_a_host_who_is_heard_of_again_has_not_left(self):
        """A server that was started again answered 'not known' once; a host's line was cut for a while."""
        clock, logs = Clock(), []

        class Watch:
            known, error = False, None

            def latest(self):
                return {'state': 'started'}

            def gone(self):
                return not self.known
        watch, lobby = Watch(), [[]]
        for share in (loadview.Share(watch=watch, clock=clock, log=logs.append, joiner=True),
                      loadview.Share(ask=lambda step: lobby[0], clock=clock, log=logs.append, joiner=True)):
            board = loadview.begin(2, 3, arm_at=clock.now, clock=clock)
            try:
                loadview.client_line(1, FIRST)

                def seconds(n):
                    for _ in range(n):
                        clock.now += 1
                        share.tick([{'slot': 1, 'name': 'Anna', 'host': True}, {'slot': 2, 'name': 'Ben'}])
                        if share.asking is not None:
                            share.asking.join(5)
                    return share.host_gone, board.view()['warn']
                seconds(10)
                lobby[0] = None
                self.assertEqual(seconds(40), ('left' if share.watch else 'lost', True))
                if share.watch:                       # the server does not answer at all: that is no word that he is there
                    watch.known, watch.error = True, OSError('timed out')
                    self.assertEqual(seconds(5), ('left', True))
                watch.known, watch.error, lobby[0] = True, None, []
                self.assertEqual(seconds(5), (None, False))
            finally:
                loadview.end()
        self.assertEqual(len([line for line in logs if 'the host is there after all' in line]), 2)

    def test_a_game_without_the_server_waits_for_a_host_who_had_answered(self):
        said = []

        def once(step):
            said.append(step)
            return [] if len(said) == 1 else None
        share, _head, _logs = self.gone([None], ask=once, lan=True, seconds=10)
        self.assertIsNone(share.host_gone)
        said.clear()
        share, _head, _logs = self.gone([None], ask=once, lan=True)
        self.assertEqual(share.host_gone, 'lost')
        share, _head, _logs = self.gone([None], ask=lambda step: None, lan=True)                        # never reached at all
        self.assertIsNone(share.host_gone)

    def test_the_hosts_step_on_an_older_server_turns_off(self):
        calls = []

        class Refused(OSError):
            status, code = 403, 'forbidden'

        def send(step):
            calls.append(step)
            raise Refused('forbidden')
        sender = netplay.StepSender(send, (OSError,), log=lambda text: None, inline=True, host=True)
        sender.put('load', 0.25, None, 'lv1 read 1 1')
        sender.put('load', 0.5, None, 'lv1 build 1 9')
        self.assertTrue(sender.off)
        self.assertEqual(len(calls), 1)


class HostLobbyAnswers(unittest.TestCase):
    """A LAN (or direct) joiner asks the host's lobby TCP: its phase in, every phase out."""

    def test_a_round_trip(self):
        import netplay_fakes as fakes
        folder = fakes.Folder()
        port = fakes.free_port_pair()
        allow = netlan.AllowList(folder.path / 'allow.txt')
        host = netlan.GameHost(port, 3, 'rel-1', 'kit-1', allow, log=lambda text: None, token='ab' * 16)
        clock = Clock()
        loadview.begin(1, 3, arm_at=clock.now, clock=clock)
        stop = threading.Event()

        def serve():
            while not stop.is_set():
                host.poll()
                time.sleep(0.01)
        thread = threading.Thread(target=serve, daemon=True)
        thread.start()
        try:
            ask = loadview.ask_host([('127.0.0.1', port)], 'ab' * 16, 2)
            rows = ask(loadview.step_for('build', 4, 40))
            got = {row['slot']: row for row in rows}
            self.assertEqual(loadview.parse_step(got[2]['step'])[0], 'build')
            self.assertEqual(loadview.parse_step(got[1]['step'])[0], 'menu')
            self.assertIsNone(loadview.ask_host([('127.0.0.1', port)], 'cd' * 16, 2)(None))   # wrong key: refused
            self.assertIsNone(loadview.ask_host([('127.0.0.1', port)], 'ab' * 16, 1)(None))   # the host's own slot
            self.assertIsNone(loadview.ask_host([('127.0.0.1', port)], 'é' * 4, 2)(None))     # not ASCII: refused, no error
            self.assertEqual(len(loadview.ask_host([('127.0.0.1', port)], 'ab' * 16, 3)(None)), 3)   # the host still answers
        finally:
            stop.set()
            thread.join(2)
            loadview.end()
            host.close()
            folder.cleanup()


class RoundWaitsForPlayersOnTheirWay(unittest.TestCase):
    """The round after a restart starts START_AFTER_S after hosting without a missing player, but not while that
    player's launcher said it is on its way back (the lobby's away rows): then at most START_HOLD_MAX_S."""

    def job(self):
        from types import SimpleNamespace
        logs = []
        job = SimpleNamespace(config=SimpleNamespace(start_after=90), saved={'names': {}},
                              flow=SimpleNamespace(log=logs.append))
        return job, logs

    def test_on_the_way_is_waited_for_and_silent_is_not(self):
        from unittest import mock
        from lockstep.launcher import nethost, rejoin
        job, logs = self.job()
        game = {'hosting_since': 1000.0}
        restarting = [{'slot': 3, 'step': {'what': 'restart', 'age_s': 40}}]
        with mock.patch('time.time', return_value=1000.0 + 89):
            self.assertFalse(nethost.HostJob.start_after_due(job, game, ()))
        with mock.patch('time.time', return_value=1000.0 + 91):
            self.assertTrue(nethost.HostJob.start_after_due(job, game, ()))                   # nobody heard of: left out
            self.assertFalse(nethost.HostJob.start_after_due(job, game, restarting))          # on its way: waited for
            self.assertTrue(nethost.HostJob.start_after_due(job, game, [{'slot': 3, 'step': {'what': 'error'}}]))
        self.assertEqual(len([line for line in logs if 'waits for player(s) 3' in line]), 1)
        with mock.patch('time.time', return_value=1000.0 + rejoin.START_HOLD_MAX_S):
            self.assertTrue(nethost.HostJob.start_after_due(job, game, restarting))           # never for good


class Window(unittest.TestCase):
    def feed(self, clock, folder):
        feed = progress.Feed(Path(folder) / 'p.json', log=lambda text: None, launch=False, clock=clock)
        feed.begin('join', {'players': 3, 'slot': 2})
        return feed

    def test_the_board_is_in_the_file_only_while_the_load_is_shown(self):
        clock = Clock()
        with tempfile.TemporaryDirectory() as folder:
            feed = self.feed(clock, folder)
            board = loadview.begin(2, 3, arm_at=clock.now, clock=clock)
            try:
                board.take_master(answer((1, None, {'host': True}), (3, coded('read', 1, 1), {})), clock.now)
                self.assertNotIn('loads', feed.snapshot())            # not at the load yet
                self.assertTrue(feed.snapshot()['hide_when_x4'])
                feed.tracker.enter('loading')
                snap = feed.snapshot()
                self.assertEqual([row['slot'] for row in snap['loads']['rows']], [1, 2, 3])
                self.assertFalse(snap['hide_when_x4'])                 # the banner stays over X4 during the load
                board.client_line(IN_GAME)
                self.assertNotIn('loads', feed.snapshot())
            finally:
                loadview.end()

    @unittest.skipUnless(sys.platform == 'win32', 'GDI drawing')
    def test_the_banner_and_the_window_draw_it(self):
        clock = Clock()
        board = loadview.Board(1, 3, arm_at=clock.now, clock=clock)
        board.names([{'slot': 1, 'name': 'Host', 'host': True}])
        clock.now += 130
        board.take_master(answer((2, coded('prep', 5, 130), {'name': 'Quick'}),
                                 (3, coded('build', 30, 130, age=40), {'name': 'Slow'})), clock.now)
        snap = {'state': 'active', 'title': 'Joining the game', 'step': 'loading', 'steps': [], 'fraction': 0.5,
                'loads': board.view()}
        self.assertEqual({row['state'] for row in snap['loads']['rows']}, {'loading', 'silent'})
        small = progresswin.render(snap, 1.0, True)
        large = progresswin.render(snap, 1.0, False)
        self.assertGreater(small[1], 120)                           # the title, the line and three rows
        self.assertGreater(large[1], small[1])



class ProgressWindowZOrderTest(unittest.TestCase):
    """Several launchers' progress windows on one PC (13 Dec: "the loading bars fight to get on top of the other
    window"): a window raises itself to the top when it appears or when a window other than a progress window covers
    it, never at every update only to pass the other progress windows. Synthetic: user32 mocked."""

    def flags_of_updates(self, covered_answers):
        from unittest import mock
        app = progresswin.App('unused.json', 0)
        app.hwnd = 7
        calls = []
        user32 = mock.MagicMock()
        user32.SetWindowPos.side_effect = lambda hwnd, after, x, y, w, h, flags: calls.append((after, flags))
        answers = iter(covered_answers)
        with mock.patch.object(progresswin, 'user32', user32), mock.patch.object(progresswin, 'W', mock.MagicMock(HWND=lambda v: v)), \
                mock.patch.object(progresswin, 'covered', lambda hwnd: next(answers)), \
                mock.patch.object(app, 'read'), mock.patch.object(app, 'decide', return_value=(True, False, False)), \
                mock.patch.object(app, 'place', return_value=(0, 0, 900, 300)), \
                mock.patch.object(app, 'front', return_value=(None, 'game')):   # X4 in front (loadbar-1: z_action)
            for _ in range(len(covered_answers) + 1):   # the first one shows the window: no question asked
                app.update()
        return calls

    def test_raised_when_shown_and_when_covered_never_else(self):
        calls = self.flags_of_updates([False, False, True, False])
        topmost = [after == progresswin.HWND_TOPMOST and not flags & progresswin.SWP_NOZORDER for after, flags in calls]
        self.assertEqual(topmost, [True, False, False, True, False])
        for after, flags in calls:
            self.assertTrue(flags & progresswin.SWP_NOACTIVATE)


ACTIVE = {'kind': 'host', 'state': 'active', 'step': 'preparing', 'step_label': 'Preparing the game', 'fraction': 0.2,
          'restart': False, 'show': True, 'title': 'Starting your multiplayer game'}


class LoadingBarPlaceTest(unittest.TestCase):
    """The player drags the loading bar anywhere; its place is kept for the next start; a place on a screen that is gone
    falls back to the default place (loadbar-1, owner 14 Dec). Synthetic screens (documentation values)."""

    ONE = [[0, 0, 1920, 1040]]                              # one 1920 x 1080 screen, taskbar 40 px
    TWO = [[0, 0, 1920, 1040], [-1920, 0, 0, 1040]]         # a second screen left of it

    def test_on_a_screen_it_stays(self):
        self.assertEqual(progresswin.fit_position((100, 200), (900, 300), self.ONE), (100, 200))
        self.assertEqual(progresswin.fit_position((-1500, 300), (900, 300), self.TWO), (-1500, 300))
        self.assertEqual(progresswin.fit_position((1700, 300), (900, 300), self.ONE), (1700, 300))   # 220 px still on it

    def test_a_screen_gone_or_off_every_screen_is_no_place(self):
        self.assertIsNone(progresswin.fit_position((-1500, 300), (900, 300), self.ONE))   # the left screen unplugged
        self.assertIsNone(progresswin.fit_position((1850, 300), (900, 300), self.ONE))    # 70 px: no grip left
        self.assertIsNone(progresswin.fit_position((100, -20), (900, 300), self.ONE))     # its top above the screen
        self.assertIsNone(progresswin.fit_position((100, 1020), (900, 300), self.ONE))    # under the taskbar
        self.assertIsNone(progresswin.fit_position(None, (900, 300), self.ONE))
        self.assertIsNone(progresswin.fit_position((100, 100), (900, 300), []))

    def test_the_file_keeps_each_mode_and_survives_damage(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / 'sub' / 'progress-window.json'
            self.assertEqual(progresswin.load_places(path), {})
            self.assertTrue(progresswin.save_place(path, 'large', (-1500, 300)))
            self.assertTrue(progresswin.save_place(path, 'compact', (40, 18)))
            self.assertEqual(progresswin.load_places(path), {'large': (-1500, 300), 'compact': (40, 18)})
            self.assertEqual(list(path.parent.iterdir()), [path])   # no temporary file left
            path.write_text('{"large": [1, "x"], "compact": true}', encoding='utf-8')
            self.assertEqual(progresswin.load_places(path), {})
            path.write_text('not json', encoding='utf-8')
            self.assertEqual(progresswin.load_places(path), {})
            self.assertTrue(progresswin.save_place(path, 'large', (5, 6)))
            self.assertEqual(progresswin.load_places(path), {'large': (5, 6)})
        self.assertFalse(progresswin.save_place(None, 'large', (1, 2)))

    def player_place(self, places, areas, lane=1):
        from unittest import mock
        app = progresswin.App('unused.json', 0, settings='unused-settings.json')
        app.places = dict(places)
        with mock.patch.object(progresswin, 'user32', mock.MagicMock()), \
                mock.patch.object(progresswin, 'monitor_scale', lambda hmon: 1.0), \
                mock.patch.object(progresswin, 'work_areas', lambda: areas), \
                mock.patch.object(app, 'measure', return_value=300):
            return app, app.player_place(False, {'lane': lane})

    def test_the_window_opens_where_the_player_put_it_unless_that_screen_is_gone(self):
        app, place = self.player_place({'large': (-1500, 300)}, self.TWO)
        self.assertEqual(place, (-1500, 300, 900, 300))
        app, place = self.player_place({'large': (-1500, 300)}, self.TWO, lane=2)   # a second session: 48 px lower
        self.assertEqual(place, (-1500, 348, 900, 300))
        app, place = self.player_place({'large': (-1500, 300)}, self.ONE)
        self.assertIsNone(place)                    # the default place
        self.assertEqual(app.places, {})            # and from then on
        app, place = self.player_place({}, self.ONE)
        self.assertIsNone(place)

    def test_offscreen_tests_keep_no_place(self):
        app = progresswin.App('unused.json', 0, offscreen=True)
        self.assertIsNone(app.settings)


class LoadingBarDragTest(unittest.TestCase):
    """A press on the body and a pointer move of more than a few pixels drags the window (no activation, no z change);
    a press on a control or a button stays a click. user32 mocked."""

    def drive(self, down, moves, snap=ACTIVE):
        from unittest import mock
        with tempfile.TemporaryDirectory() as tmp:
            settings = Path(tmp) / 'progress-window.json'
            app = progresswin.App('unused.json', 0, settings=settings)
            app.hwnd, app.snap, app.scale, app.compact = 7, dict(snap), 1.0, False
            user32 = mock.MagicMock()
            user32.GetCapture.return_value = 7
            with mock.patch.object(progresswin, 'user32', user32):
                app.press_down(7, down[0] | (down[1] << 16))
                for x, y in moves:
                    if app.drag is not None:
                        app.drag_to(7, (x & 0xFFFF) | ((y & 0xFFFF) << 16))
                dragged = app.end_drag()
            return app, user32, dragged, progresswin.load_places(settings)

    def test_a_drag_moves_and_is_kept(self):
        app, user32, dragged, kept = self.drive((300, 150), [(302, 151), (500, 100)])
        self.assertTrue(dragged)
        moves = [c.args for c in user32.SetWindowPos.call_args_list]
        self.assertEqual(len(moves), 1)               # the 2 px wobble is no move
        hwnd, after, x, y, _w, _h, flags = moves[0]
        self.assertEqual((x, y), (200, -50))
        self.assertEqual(flags, progresswin.SWP_NOACTIVATE | progresswin.SWP_NOSIZE | progresswin.SWP_NOZORDER)
        self.assertEqual(kept, {'large': (200, -50)})
        user32.ReleaseCapture.assert_called_once()

    def test_a_press_without_a_move_is_a_click(self):
        app, user32, dragged, kept = self.drive((300, 150), [(301, 152)])
        self.assertFalse(dragged)
        self.assertEqual(kept, {})
        user32.SetWindowPos.assert_not_called()

    def test_a_press_on_a_control_is_no_drag(self):
        (bx, by, _bw, _bh), = [box for name, box in progresswin.controls(ACTIVE, progresswin.WIDTH, False)
                               if name == 'minimize']
        app, user32, dragged, kept = self.drive((bx + 5, by + 5), [(bx + 200, by + 200)])
        self.assertFalse(dragged)
        user32.SetCapture.assert_not_called()


class LoadingBarControlsTest(unittest.TestCase):
    """While a wait runs: only _ (no x that looks like it stops the load); a failure or a word: x and _."""

    def test_controls_by_state(self):
        running = progresswin.controls(ACTIVE, progresswin.WIDTH, False)
        self.assertEqual([name for name, _ in running], ['minimize'])
        self.assertEqual(running[0][1], progresswin.close_box(progresswin.WIDTH, False))   # in the corner
        failed = progresswin.controls(dict(ACTIVE, state='failed'), progresswin.WIDTH, False)
        self.assertEqual([name for name, _ in failed], ['close', 'minimize'])
        self.assertLess(failed[1][1][0] + failed[1][1][2], failed[0][1][0])   # _ left of x, apart
        self.assertEqual([n for n, _ in progresswin.controls(dict(ACTIVE, state='info'), 1000, True)], ['close', 'minimize'])

    def test_hit_at_a_scale(self):
        snap = dict(ACTIVE, state='failed')
        for name, (x, y, w, h) in progresswin.controls(snap, progresswin.WIDTH, False):
            self.assertEqual(progresswin.hit_control(snap, progresswin.WIDTH, False, (x + w / 2) * 1.5, (y + h / 2) * 1.5, 1.5), name)
        self.assertIsNone(progresswin.hit_control(snap, progresswin.WIDTH, False, 100, 100, 1.5))

    def test_every_state_still_draws(self):
        for snap in (ACTIVE, dict(ACTIVE, state='failed', failure={'title': 'x', 'lines': ['y']}), dict(ACTIVE, state='info')):
            for compact in (False, True):
                width, height, pixels = progresswin.render(snap, 1.0, compact)
                self.assertGreater(height, 40)

    def test_taskbar_text(self):
        # what changes stands first: the taskbar's button shows the beginning alone
        self.assertEqual(progresswin.taskbar_title(ACTIVE), "20 % - Starting your multiplayer game - Silver's Multiplayer Mod")
        self.assertTrue(progresswin.taskbar_title(dict(ACTIVE, state='failed')).endswith(" - Silver's Multiplayer Mod"))


class LoadingBarMinimizeTest(unittest.TestCase):
    """Minimized, the window stays so while the wait only progresses; it comes back by the player's click, and by itself
    once at each new state that asks for the player: a failure, a word, a step taking too long, the desync restart's
    notice, a step where the player presses Start."""

    def test_what_asks_for_the_player(self):
        key = progresswin.attention_key
        self.assertIsNone(key(ACTIVE))
        self.assertIsNone(key(dict(ACTIVE, step='players', step_label=progress.KINDS['join']['labels']['players'])))
        self.assertEqual(key(dict(ACTIVE, step='players', step_label=progress.KINDS['host']['labels']['players'])),
                         ('press', 'players'))
        self.assertEqual(key(dict(ACTIVE, stuck=True))[0], 'stuck')
        self.assertEqual(key(dict(ACTIVE, restart=True, kind='restart_join'))[0], 'restart')
        self.assertEqual(key(dict(ACTIVE, state='failed', failure={'title': 'A'})), ('failed', 'A'))
        self.assertEqual(key(dict(ACTIVE, state='info'))[0], 'info')
        self.assertIsNone(key(dict(ACTIVE, state='done')))
        self.assertIsNone(key(None))

    def test_progress_never_restores_an_answer_does_once(self):
        m = progresswin.MinimizeState()
        m.progress(ACTIVE)
        m.minimize()
        for fraction in (0.3, 0.5, 0.7):
            self.assertFalse(m.progress(dict(ACTIVE, fraction=fraction, step='loading', step_label='Loading the save')))
            self.assertTrue(m.minimized)
        failed = dict(ACTIVE, state='failed', failure={'title': 'A'})
        self.assertTrue(m.progress(failed))
        self.assertFalse(m.minimized)
        m.minimize()                                  # the player puts it away again: the same failure leaves it so
        self.assertFalse(m.progress(failed))
        self.assertTrue(m.minimized)
        self.assertTrue(m.progress(dict(failed, failure={'title': 'B'})))   # another one: back
        self.assertFalse(m.minimized)
        m.minimize()
        m.restore()                                   # the player's click
        self.assertFalse(m.minimized)

    def test_the_restart_notice_and_the_press_state_restore(self):
        for snap in (dict(ACTIVE, restart=True, kind='restart_host', step='closing'),
                     dict(ACTIVE, step='players', step_label='Players join, you press Start'),
                     dict(ACTIVE, stuck=True)):
            m = progresswin.MinimizeState()
            m.progress(ACTIVE)
            m.minimize()
            self.assertTrue(m.progress(snap))
            self.assertFalse(m.minimized)

    def updates(self, snaps, minimize_after=1, front='game'):
        """The window through update() with Windows mocked: (SetWindowPos calls, ShowWindow commands, user32)."""
        from unittest import mock
        app = progresswin.App('unused.json', 0, settings='unused-settings.json')
        app.hwnd = 7
        user32 = mock.MagicMock()
        user32.IsIconic.return_value = False
        user32.GetWindowLongW.return_value = progresswin.WS_EX_TOPMOST | progresswin.WS_EX_TOOLWINDOW
        state = {'snap': None}
        with mock.patch.object(progresswin, 'user32', user32), \
                mock.patch.object(progresswin, 'W', mock.MagicMock(HWND=lambda v: v)), \
                mock.patch.object(progresswin, 'covered', lambda hwnd: False), \
                mock.patch.object(progresswin, 'is_above', lambda hwnd, other: True), \
                mock.patch.object(app, 'read', lambda: setattr(app, 'snap', state['snap'])), \
                mock.patch.object(app, 'decide', return_value=(True, False, False)), \
                mock.patch.object(app, 'place', return_value=(0, 0, 900, 300)), \
                mock.patch.object(app, 'front', return_value=(5, front)):
            for i, snap in enumerate(snaps):
                if i == minimize_after:
                    app.minimize_now()
                state['snap'] = snap
                app.update()
        return app, user32

    def test_a_minimized_window_stays_down_through_progress(self):
        snaps = [dict(ACTIVE, fraction=f / 10) for f in range(1, 8)]
        app, user32 = self.updates(snaps)
        shows = [c.args[1] for c in user32.ShowWindow.call_args_list]
        self.assertEqual(shows.count(progresswin.SW_SHOWMINNOACTIVE), 1)
        self.assertNotIn(progresswin.SW_SHOWNOACTIVATE, shows[1:])
        self.assertEqual(len(user32.SetWindowPos.call_args_list), 1)   # only the first show, before the _
        self.assertTrue(app.iconic)
        self.assertEqual(user32.SetWindowTextW.call_args.args[1], progresswin.taskbar_title(snaps[-1]))
        user32.SetForegroundWindow.assert_not_called()
        user32.SetActiveWindow.assert_not_called()

    def test_a_failure_brings_it_back_without_the_focus(self):
        snaps = [ACTIVE, dict(ACTIVE, fraction=0.4), dict(ACTIVE, state='failed', failure={'title': 'A'})]
        app, user32 = self.updates(snaps, front='other')
        self.assertFalse(app.iconic)
        self.assertTrue(app.visible)
        after, flags = user32.SetWindowPos.call_args.args[1], user32.SetWindowPos.call_args.args[6]
        self.assertTrue(flags & progresswin.SWP_NOACTIVATE)
        user32.SetForegroundWindow.assert_not_called()
        user32.SetActiveWindow.assert_not_called()


class LoadingBarZOrderTest(unittest.TestCase):
    """Over X4 (and the desktop, the launcher, the window that was in front when it appeared), never over a program the
    player brought to the front; two bars of two sessions never take turns (13 Dec). Pure decisions + a z-order model."""

    def test_what_is_in_front(self):
        kind = progresswin.front_kind
        own = {100, 101}
        self.assertEqual(kind(None, 0, '', '', 0, own, None), 'none')
        self.assertEqual(kind(9, 4, 'Progman', 'explorer.exe', 0, own, None), 'none')
        self.assertEqual(kind(9, 4, 'Shell_TrayWnd', 'explorer.exe', 0, own, None), 'none')
        self.assertEqual(kind(9, 200, 'Chrome_WidgetWin_1', 'chrome.exe', 0, own, 9), 'none')   # in front when it appeared
        self.assertEqual(kind(9, 300, 'X4', 'x4.exe', 0, own, None), 'game')
        self.assertEqual(kind(9, 301, 'Whatever', 'other.exe', 301, own, None), 'game')
        self.assertEqual(kind(9, 101, 'Lobby', 'pythonw.exe', 0, own, None), 'ours')
        self.assertEqual(kind(9, 200, 'Chrome_WidgetWin_1', 'chrome.exe', 0, own, 8), 'other')

    def test_decisions(self):
        z = progresswin.z_action
        self.assertEqual(z(True, True, 'game', False, False), 'top')
        self.assertEqual(z(False, True, 'game', False, False), 'keep')
        self.assertEqual(z(False, True, 'game', False, True), 'top')       # a program over it while X4 is in front
        self.assertEqual(z(False, False, 'game', False, False), 'top')     # the player went back to X4
        self.assertEqual(z(False, True, 'none', False, False), 'keep')
        self.assertEqual(z(False, True, 'other', True, False), 'below')    # a browser to the front: behind it
        self.assertEqual(z(False, False, 'other', False, False), 'keep')   # behind it already
        self.assertEqual(z(True, True, 'other', False, False), 'below')

    def test_x4_closing_hands_the_front_on(self):
        self.assertTrue(progresswin.inherits_exempt(5, 'game', False))
        self.assertFalse(progresswin.inherits_exempt(5, 'game', True))     # X4 still there: the player chose
        self.assertFalse(progresswin.inherits_exempt(5, 'other', False))
        self.assertFalse(progresswin.inherits_exempt(None, None, False))

    def model(self, front, updates=20):
        """Windows top to bottom: two bars (A, B) and the front window F. Raises = changes of the stack by the bars."""
        stack = [('F', False)]
        bars = {'A': False, 'B': False}   # shown yet
        raises = 0
        for i in range(updates):
            for bar in ('A', 'B'):
                names = [n for n, _ in stack]
                topmost = bar in names and dict(stack)[bar]
                above = bar in names and names.index(bar) < names.index('F')
                cover = bar in names and any(n not in ('A', 'B') and t for n, t in stack[:names.index(bar)])
                action = progresswin.z_action(not bars[bar], topmost, front, above, cover)
                bars[bar] = True
                if action == 'keep':
                    continue
                raises += 1
                stack = [(n, t) for n, t in stack if n != bar]
                if action == 'top':
                    stack.insert(0, (bar, True))
                else:
                    stack.insert([n for n, _ in stack].index('F') + 1, (bar, False))
        return raises, [n for n, _ in stack]

    def test_two_bars_never_take_turns(self):
        self.assertEqual(self.model('game'), (2, ['B', 'A', 'F']))     # over X4: each raised once, when shown
        self.assertEqual(self.model('other'), (2, ['F', 'B', 'A']))    # a browser in front: each behind it once
        self.assertEqual(self.model('none'), (2, ['B', 'A', 'F']))


if __name__ == '__main__':
    unittest.main()
