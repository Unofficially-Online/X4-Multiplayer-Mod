"""X4 on its way to its start menu (src/lockstep/launcher/menuwait.py, session.wait_for_log's watch, 28 Dec): an X4 that is
late is waited for with a word and a button, and a start whose expansions Steam had not confirmed is made once more. With
small processes that write the log as X4 does; no X4, no window."""
import subprocess
import sys
import tempfile
import threading
import time
import unittest
from pathlib import Path
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'src'))
from lockstep.launcher import instance, menuwait, netlobby, progress, progresswin, session, stuckstart  # noqa: E402

REFUSED = "[Init   ] 0.00 DLC 'X4: %s' is not owned, ignoring installed Egosoft extension '%s'\n"
FIGURE = ("[=ERROR=] 0.00 Failed to create macro 'x4lan_figure_character_player_custom_m_terran_afr_macro' - no template "
          "'character_terran_male_01' found\n")
TERRAN = REFUSED % ('Cradle of Humanity', 'ego_dlc_terran')


class Words(unittest.TestCase):
    def setUp(self):
        self.lines, self.shown, self.press = [], [], []
        self.wait = menuwait.MenuWait(self.lines.append, self.shown.append, lambda: bool(self.press and self.press.pop()))

    def test_each_state_has_its_own_words_and_the_button(self):
        self.assertTrue(self.wait.late(240, 240, 0))
        self.assertEqual(self.shown[-1]['left'], 'X4 has not begun')
        self.assertEqual(self.shown[-1]['ask'], {'label': 'Start X4 again', 'act': 'x4_again'})
        self.assertTrue(self.wait.late(250, 5, 900))
        self.assertEqual(self.shown[-1]['left'], 'X4 is still starting')
        self.assertTrue(self.wait.late(320, 75, 900))
        self.assertEqual(self.shown[-1]['left'], 'X4 stands still')
        self.assertIn('for 1 minute.', self.shown[-1]['note'])
        said = len(self.lines)
        for second in range(321, 420):   # the words follow the minutes, the log says each state once
            self.assertTrue(self.wait.late(second, second - 245, 900))
        self.assertEqual((len(self.lines), len(self.shown)), (said, 4))
        self.wait.over()
        self.assertIsNone(self.shown[-1])

    def test_it_ends_by_itself_only_when_nothing_moves_or_for_good(self):
        self.assertTrue(self.wait.late(1700, 2, 5000000))          # it still writes
        with self.assertRaisesRegex(SystemExit, 'did not reach its main menu in 30 minutes: it was still writing'):
            self.wait.late(1800, 2, 5000000)
        with self.assertRaisesRegex(SystemExit, 'had written nothing for 10 minutes'):
            self.wait.late(700, 600, 900)
        with self.assertRaisesRegex(SystemExit, 'it never began'):
            self.wait.late(600, 600, 0)
        self.assertTrue([line for line in self.lines if 'it never began' in line])   # in the launcher's log too

    def test_the_button_starts_x4_again(self):
        self.wait.late(240, 240, 900)
        self.press.append(True)
        with self.assertRaises(menuwait.StartAgain) as caught:
            self.wait.late(241, 241, 900)
        self.assertEqual(caught.exception.pause_s, 0)

    def test_expansions_steam_had_not_confirmed(self):
        self.wait.text(TERRAN + FIGURE * (menuwait.FIGURE_TRIES - 1) + FIGURE[:40])     # a row may come in two pieces
        with self.assertRaises(menuwait.StartAgain) as caught:
            self.wait.text(FIGURE[40:])
        self.assertIn('ego_dlc_terran', str(caught.exception))
        self.assertEqual(caught.exception.pause_s, menuwait.STEAM_PAUSE_S)
        self.wait.begin()
        self.wait.text(FIGURE * 100)                                    # no refusal in this X4's log: nothing to do with Steam
        with self.assertRaisesRegex(SystemExit, 'Steam does not confirm these X4 expansions: Cradle of Humanity. '):
            self.wait.text(TERRAN + FIGURE)

    def test_a_player_without_two_expansions_starts_as_ever(self):
        self.wait.text(REFUSED % ('Hyperion Pack', 'ego_dlc_mini_01') + REFUSED % ('Envoy Pack', 'ego_dlc_mini_02') + 'x\n' * 500)
        self.assertEqual((self.lines, self.shown), ([], []))

    def test_what_the_player_reads_is_whole(self):
        names = ['X4: ' + name for name in ('Kingdom End', 'Hyperion Pack', 'Envoy Pack', 'Tides of Avarice',
                                            'Split Vendetta', 'Cradle of Humanity', 'Timelines')]
        text = menuwait.not_confirmed(names)
        self.assertEqual(progress.plain_reason(text), text)
        self.assertIn('Kingdom End, Hyperion Pack, Envoy Pack and 4 more', text)


class Lobby(netlobby.LobbyGame):
    """A lobby's X4 as small processes: each writes its text, then stays."""
    log_path = property(lambda self: self.path)

    def __init__(self, folder, texts):
        self.path, self.lines = Path(folder) / 'x4ls-c1.log', []
        self.log, self.run_dir, self.lane = self.lines.append, Path(folder) / 'run', 1
        self.lock, self.form, self.record = threading.RLock(), object(), {'pids': []}
        self.closed_here, self.tried_again, self.start_wait, self.texts = None, False, 0.3, list(texts)
        self.started, self.stuck = [], None
        self.proc = self.spawn(self.form)

    def stuck_watch(self):
        return self.stuck

    def spawn(self, form):
        self.spawned_at = time.monotonic()
        work = f"import sys, time; open({str(self.path)!r}, 'w').write({self.texts.pop(0)!r}); time.sleep(60)"
        self.started.append(subprocess.Popen([sys.executable, '-I', '-c', work]))
        return self.started[-1]

    def save_record(self):
        pass


class Starts(unittest.TestCase):
    def run_with(self, texts, asked=lambda: False, stands=None):
        shown = []
        with tempfile.TemporaryDirectory() as folder, mock.patch.object(netlobby, 'NEVER_BEGAN_PAUSE_S', 0), \
                mock.patch.object(menuwait, 'STEAM_PAUSE_S', 0), mock.patch.object(netlobby.lobby, 'stamp_pid'), \
                mock.patch.object(netlobby.progress, 'event'), mock.patch.object(instance, 'freed', return_value=0), \
                mock.patch.object(netlobby.progress, 'menu_late', shown.append), \
                mock.patch.object(netlobby.progress, 'load_asked', asked):
            game = Lobby(folder, texts)
            if stands:
                game.start_wait, game.stuck = 30, stuckstart.StuckStart(1, game.log, stands(game), clock=iter(range(0, 10**9, 5)).__next__)
            try:
                try:
                    answer = game.wait_start_menu()
                except SystemExit as error:
                    answer = str(error)
                kept = [path.read_text() for path in sorted((Path(folder) / 'run').rglob('engine-output.log'))]
                return answer, game, shown, kept
            finally:
                for proc in game.started:
                    if proc.poll() is None:
                        proc.kill()
                    proc.wait(30)

    def test_a_start_without_the_confirmed_expansions_is_made_once_more(self):
        bad = TERRAN + FIGURE * 30
        answer, game, shown, kept = self.run_with([bad, 'Entering startmenu\n'])
        self.assertIs(answer, True)
        self.assertEqual((len(game.started), kept, shown), (2, [bad], []))
        self.assertIsNotNone(game.started[0].returncode)
        self.assertEqual(game.record['pids'], [game.started[1].pid])
        answer, game, _shown, _kept = self.run_with([bad, bad, 'Entering startmenu\n'])
        self.assertIn('Steam does not confirm these X4 expansions', answer)
        self.assertEqual(len(game.started), 2)                          # once more, never twice

    def test_an_x4_that_never_begins_is_started_once_more(self):
        def stands(game):   # what /proc says: a start that did nothing since it began
            return lambda pid, profile: stuckstart.Work(pid, 5.0, frozenset({pid}), 0.4, 1.0, 900, False)
        answer, game, shown, kept = self.run_with(['', 'Entering startmenu\n'], stands=stands)
        self.assertIs(answer, True)
        self.assertEqual((len(game.started), ''.join(kept), shown), (2, '', []))
        self.assertIsNotNone(game.started[0].returncode)
        told = [line for line in game.lines if 'never_began=1' in line]
        self.assertEqual(len(told), 1)
        self.assertRegex(told[0], r'X4 pid \d+ is ended before its start menu and started again: it has no row in its log')

    def test_a_log_that_is_held_a_moment_and_one_that_stays_held(self):
        with tempfile.TemporaryDirectory() as folder, mock.patch.object(menuwait, 'LOG_PAUSE_S', 0):
            path, move, held = Path(folder) / 'x.log', menuwait.shutil.move, [PermissionError(), PermissionError()]
            path.write_text('its rows')

            def moved(a, b):
                if held:
                    raise held.pop()
                return move(a, b)
            with mock.patch.object(menuwait.shutil, 'move', moved):
                menuwait.keep_log(path, Path(folder) / 'kept')
            self.assertEqual((Path(folder) / 'kept' / 'engine-output.log').read_text(), 'its rows')
            with mock.patch.object(menuwait.shutil, 'move', side_effect=PermissionError()), \
                    self.assertRaisesRegex(SystemExit, 'X4 does not close'):
                menuwait.keep_log(path, Path(folder) / 'kept')

    def test_an_x4_that_does_not_end_gets_no_second_one_beside_it(self):
        with tempfile.TemporaryDirectory() as folder:
            game = Lobby(folder, ['x', 'y'])
            first, stuck = game.proc, mock.Mock(pid=7, poll=lambda: None)
            stuck.wait.side_effect = subprocess.TimeoutExpired('X4', 30)
            game.proc = stuck
            try:
                with mock.patch.object(session, 'kill'), self.assertRaisesRegex(SystemExit, 'Task Manager'):
                    game.start_anew(stuck, menuwait.StartAgain('its player asked for it'))
                self.assertEqual(len(game.started), 1)
            finally:
                first.kill()
                first.wait(30)
        self.assertEqual(progress.plain_reason(menuwait.STAYS), menuwait.STAYS)

    def test_the_players_button_starts_a_late_x4_again(self):
        presses = iter([False, False, True])
        answer, game, shown, _kept = self.run_with(['it waits for a message\n', 'Entering startmenu\n'],
                                                   lambda: next(presses, False))
        self.assertIs(answer, True)
        self.assertEqual(len(game.started), 2)
        self.assertEqual((shown[0]['left'], shown[-1]), ('X4 is still starting', None))

    def test_a_late_x4_that_comes_is_waited_for(self):
        slow = 'x\n'
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / 'log'
            path.write_text(slow)
            proc = mock.Mock(poll=lambda: None)
            late = []

            class Watch:
                def text(self, new):
                    pass

                def look(self, pid):
                    pass

                def ended(self):
                    pass

                def late(self, waited, quiet, size):
                    late.append(size)
                    if len(late) == 3:
                        with open(path, 'a') as f:
                            f.write('Entering')
                    if len(late) == 5:
                        with open(path, 'a') as f:
                            f.write(' startmenu')
                    return len(late) < 50
            session.wait_for_log(path, 'Entering startmenu', proc, 0, watch=Watch())
            self.assertLess(len(late), 10)
            with self.assertRaisesRegex(SystemExit, 'after 0 s'):       # without a watch as ever
                session.wait_for_log(path, 'never there', proc, 0)


class Window(unittest.TestCase):
    def test_the_window_shows_the_words_and_the_button_and_hears_its_press(self):
        with tempfile.TemporaryDirectory() as folder:
            feed = progress.Feed(Path(folder) / 'p.json', log=lambda text: None, launch=False)
            feed.begin('launch', None)
            feed.event('x4_started', pid=1)
            left, note = menuwait.words('works', 300, 1)
            feed.menu_late({'left': left, 'note': note, 'ask': dict(menuwait.BUTTON)})
            snap = feed.snapshot()
            self.assertEqual((snap['left'], snap['note']), (left, note))
            self.assertEqual(progresswin.failure_buttons(snap), [('Start X4 again', 'x4_again')])
            self.assertFalse(feed.load_asked())
            progresswin.write_answer(feed.path, snap)
            feed.menu_late({'left': left, 'note': note, 'ask': dict(menuwait.BUTTON)})   # other words lose no press
            self.assertTrue(feed.load_asked())
            feed.menu_late(None)
            self.assertEqual(progresswin.failure_buttons(feed.snapshot()), [])

    def test_a_restarts_window_ends_the_sentence_once(self):
        with tempfile.TemporaryDirectory() as folder:
            feed = progress.Feed(Path(folder) / 'p.json', log=lambda text: None, launch=False)
            feed.rejoin('host', {'phase': 'restarting'}, {'slot': 1})
            feed.end({'outcome': 'failed', 'error': True, 'ended': 'X4 did not come. A message may have waited.'})
            self.assertEqual(feed.tracker.failure['lines'],
                             ['The launcher stopped: X4 did not come. A message may have waited.'])


if __name__ == '__main__':
    unittest.main()
