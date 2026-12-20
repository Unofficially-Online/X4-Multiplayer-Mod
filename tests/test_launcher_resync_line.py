"""The page's one progress line during a Resync (resyncline.py). Synthetic: no X4, no master."""
import sys
import threading
import time
import unittest
import unittest.mock
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'src'))
from lockstep.launcher import rejoin, resyncline  # noqa: E402


class ResyncLineTest(unittest.TestCase):
    def setUp(self):
        self.kept = rejoin.RESYNC_T0[0]
        rejoin.RESYNC_T0[0] = None

    def tearDown(self):
        rejoin.RESYNC_T0[0] = self.kept

    def test_nothing_while_no_resync_runs(self):
        self.assertIsNone(resyncline.since())
        self.assertIsNone(resyncline.line(resyncline.HOST_SAVING))
        self.assertEqual(resyncline.with_line(resyncline.LOADING, 'a', 'b'), ('a', 'b'))

    def test_line_has_the_phase_and_the_seconds_since_the_press(self):
        rejoin.RESYNC_T0[0] = time.monotonic() - 42.4
        text = resyncline.line(resyncline.HOST_SAVING)
        self.assertEqual(text, 'Resync: The host is saving the game (42 s since the Resync).')
        self.assertEqual(resyncline.with_line(resyncline.LOADING, 'x')[0],
                         'Resync: Your game is loading (42 s since the Resync).')
        self.assertEqual(resyncline.line('w', seconds=7), 'Resync: w (7 s since the Resync).')

    def test_only_in_the_round_a_resync_continues(self):
        rejoin.RESYNC_T0[0] = time.monotonic() - 5   # a clock left over from a resync that never reached its first step

        class Config:
            rejoin = None
        self.assertFalse(resyncline.round_after(Config()))
        self.assertEqual(resyncline.with_line('w', 'a', on=resyncline.round_after(Config())), ('a',))
        Config.rejoin = {'names': {}}
        self.assertTrue(resyncline.round_after(Config()))
        said = []
        with resyncline.Ticker(said.append, 'w', every=0.02, on=False):
            time.sleep(0.06)
        self.assertEqual(said, [])

    def test_sending_words(self):
        self.assertEqual(resyncline.sending(12 << 20, 19 << 20), 'The host is sending the game: 12 of 19 MB')
        self.assertEqual(resyncline.sending(0, 13 << 20, host=False), 'Sending the game to the other players: 0 of 13 MB')
        self.assertEqual(resyncline.sending(files=2, of=3), 'The host is sending the game: 2 of 3 files there')
        self.assertEqual(resyncline.sending(), 'The host is sending the game')
        self.assertEqual(resyncline.mb(1), 1)
        self.assertEqual(resyncline.mb(0), 0)

    def test_waiting_for(self):
        self.assertEqual(resyncline.waiting_for(1), 'Waiting for 1 player')
        self.assertEqual(resyncline.waiting_for(['A', 'B']), 'Waiting for 2 players')

    def test_ticker_says_again_during_one_long_call(self):
        rejoin.RESYNC_T0[0] = time.monotonic()
        said = []
        with resyncline.Ticker(said.append, resyncline.YOU_SENDING, every=0.05):
            time.sleep(0.3)
        n = len(said)
        self.assertGreaterEqual(n, 3)   # at once, then every 0.05 s: the page's line never stands for 5 s
        self.assertTrue(all(s.startswith('Resync: Sending the game to the other players (') for s in said))
        time.sleep(0.15)
        self.assertEqual(len(said), n)   # nothing after the call
        self.assertFalse(any(t.name == 'resync-line' for t in threading.enumerate()))

    def test_ticker_silent_without_a_resync_and_never_raises(self):
        said = []
        with resyncline.Ticker(said.append, 'w', every=0.02):
            time.sleep(0.1)
        self.assertEqual(said, [])
        rejoin.RESYNC_T0[0] = time.monotonic()

        def broken(text):
            raise RuntimeError('page gone')
        with resyncline.Ticker(broken, 'w', every=0.02):
            time.sleep(0.06)


class WindowLineTest(unittest.TestCase):
    """(19 Dec, rh5) the progress window (progress.Feed's file) carries the page's resync line during a resync's restart,
    on the host and on a joiner, its seconds new at every write; ordinary loads have none."""

    def setUp(self):
        import json
        import tempfile
        from lockstep.launcher import progress
        self.json, self.progress = json, progress
        self.kept = rejoin.RESYNC_T0[0]
        rejoin.RESYNC_T0[0] = None
        self.dir = tempfile.TemporaryDirectory()
        self.mono = [1000.0]
        self.patch = unittest.mock.patch.object(resyncline.time, 'monotonic', lambda: self.mono[0])
        self.patch.start()

    def tearDown(self):
        self.patch.stop()
        rejoin.RESYNC_T0[0] = self.kept
        self.dir.cleanup()

    def feed(self):
        return self.progress.Feed(Path(self.dir.name) / 'progress-1.json', log=lambda text: None, launch=False,
                                  clock=lambda: self.mono[0])

    def written(self, feed):
        return self.json.loads(feed.path.read_text(encoding='utf-8'))

    def test_the_host_window_says_the_phase_and_the_seconds(self):
        rejoin.RESYNC_T0[0] = self.mono[0]
        f = self.feed()
        f.rejoin('host', {'phase': 'saving'}, {'slot': 1, 'players': 2})
        self.mono[0] += 4
        f.write_now()
        self.assertEqual(self.written(f)['resync'], 'Resync: The host is saving the game (4 s since the Resync).')
        f.phase('preparing', list(resyncline.with_line(resyncline.YOU_PACKING, 'Packing the saved game...')), {})
        self.mono[0] += 3
        f.tick()
        self.assertEqual(self.written(f)['resync'],
                         'Resync: Packing the game for the other players (7 s since the Resync).')
        self.assertFalse(self.written(f)['detail'].startswith('Resync:'))   # the step's own words below it
        f.phase('loading', list(resyncline.with_line(resyncline.LOADING, 'Loading')), {'load_in': 5})
        self.mono[0] += 35
        f.tick()
        written = self.written(f)
        self.assertEqual(written['resync'], 'Resync: Your game is loading (42 s since the Resync).')
        rejoin.RESYNC_T0[0] = None   # the continued game's first step closes the resync's clock
        f.tick()
        self.assertNotIn('resync', self.written(f))

    def test_a_joiner_window_says_it_before_the_page_does(self):
        rejoin.RESYNC_T0[0] = self.mono[0] - 10
        f = self.feed()
        f.rejoin('join', {'phase': 'saving'}, {'slot': 2})
        f.write_now()
        self.assertEqual(self.written(f)['resync'],
                         'Resync: The host is making the continued game (10 s since the Resync).')
        f.rejoin('join', {'phase': 'restarting'}, {'slot': 2})
        f.event('round', host=False)
        f.phase('joining', list(resyncline.with_line(
            resyncline.HOST_MAKING, 'Restarting after the desync: waiting for the host to open the continued game...')), {})
        self.assertEqual(f.tracker.step, 'host_wait')   # the step's own words still lead the wait (not the line above)
        f.phase('joining', list(resyncline.with_line(resyncline.sending(files=3, of=19), 'Joining')), {})
        self.mono[0] += 2
        f.tick()
        self.assertEqual(self.written(f)['resync'],
                         'Resync: The host is sending the game: 3 of 19 files there (12 s since the Resync).')

    def test_the_hosts_continuing_window_says_it_after_the_round(self):
        # the release pictures (19 Dec): the host's restart_host wait ends with its round; the continued game then loads
        # in a new 'Continuing your saved game' wait, which must say the line as well
        rejoin.RESYNC_T0[0] = self.mono[0]
        f = self.feed()
        f.rejoin('host', {'phase': 'saving'}, {'slot': 1, 'players': 2})
        f.rejoin('host', {'phase': 'restarting', 'text': 'stays open'}, {'slot': 1})
        self.mono[0] += 27
        f.tracker.close()                     # the round's run is over: its wait with it
        f.event('round', host=True)
        f.begin('continue', {})
        self.assertEqual(f.tracker.kind, 'continue')
        self.assertEqual(self.written(f)['title'], 'Continuing your saved game')
        self.assertEqual(self.written(f)['resync'], 'Resync: The host is saving the game (27 s since the Resync).')
        f.phase('preparing', list(resyncline.with_line(resyncline.sending(5 << 20, 43 << 20, host=False),
                                                       'Uploading the saved game')), {})
        self.mono[0] += 6
        f.tick()
        written = self.written(f)
        self.assertEqual(written['resync'],
                         'Resync: Sending the game to the other players: 5 of 43 MB (33 s since the Resync).')
        self.assertFalse(str(written.get('detail') or '').startswith('Resync:'))
        f.phase('waiting', list(resyncline.with_line(resyncline.waiting_for(1), 'Waiting')), {'slot': 1})
        f.phase('loading', list(resyncline.with_line(resyncline.LOADING, 'Loading')), {'load_in': 5})
        self.mono[0] += 40
        f.tick()
        self.assertEqual(self.written(f)['resync'], 'Resync: Your game is loading (73 s since the Resync).')

    def test_an_ordinary_continue_has_no_line(self):
        rejoin.RESYNC_T0[0] = self.mono[0] - 30   # a clock left over from a resync that never reached its first step
        f = self.feed()
        f.begin('continue', {})
        f.phase('preparing', ['Preparing the saved game'], {})
        f.phase('loading', ['Loading'], {'load_in': 5})
        self.mono[0] += 40
        f.tick()
        self.assertEqual(self.written(f)['title'], 'Continuing your saved game')
        self.assertNotIn('resync', self.written(f))

    def test_a_joiners_round_mark_never_reaches_a_later_wait(self):
        rejoin.RESYNC_T0[0] = self.mono[0]
        f = self.feed()
        f.rejoin('join', {'phase': 'saving'}, {'slot': 2})
        f.event('round', host=False)
        f.begin('join', {})                   # the restart's own wait goes on: the mark is used up
        f.tracker.close()
        f.begin('continue', {})               # a later Continue on the page
        f.tick()
        self.assertNotIn('resync', self.written(f))

    def test_an_ordinary_load_has_no_line(self):
        rejoin.RESYNC_T0[0] = self.mono[0] - 5   # a clock left over: still no line outside a resync's restart
        f = self.feed()
        f.begin('host', {'names': {'1': 'Ana'}, 'players': 1, 'slot': 1})
        f.phase('loading', ['Loading'], {'load_in': 5})
        self.mono[0] += 40
        f.tick()
        self.assertNotIn('resync', self.written(f))

    def test_the_window_draws_it_in_both_sizes(self):
        from lockstep.launcher import progresswin
        if not hasattr(progresswin, 'Surface') or sys.platform != 'win32':
            self.skipTest('the window draws with GDI (Windows)')
        rejoin.RESYNC_T0[0] = self.mono[0] - 42
        f = self.feed()
        f.rejoin('host', {'phase': 'saving'}, {'slot': 1, 'players': 2})
        f.write_now()
        snap = self.written(f)
        for compact in (False, True):
            plain = dict(snap)
            plain.pop('resync')
            self.assertGreater(progresswin.render(snap, 1.0, compact)[1], progresswin.render(plain, 1.0, compact)[1])


if __name__ == '__main__':
    unittest.main()
