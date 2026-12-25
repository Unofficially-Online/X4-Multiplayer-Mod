"""The launcher's progress window (src/lockstep/launcher/progress.py, progresswin.py): synthetic tests of the steps, the
bar, the time left, the players and the failures, fed with the launcher's real event and log formats; the window's
own decisions with its Windows calls replaced; the drawing on Windows (off screen, no window). No X4, no launcher."""
import json
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'src'))
sys.path.insert(0, str(ROOT / 'tools' / 'dev'))
from lockstep.launcher import netlobby, progress, progresswin, rejoin  # noqa: E402

# A feed's begin() starts its real ticker thread, which writes '<file>.new' and replaces the file once a second. Left
# running, it raced the temp folder's removal (Windows: WinError 145, the folder not empty: a flake under the full
# suite's load, 17 Dec). Every ticker a test starts is stopped and joined before its temp folder goes.
STARTED = []
_START_TICKER = progress.Feed.start_ticker


def _recorded_start_ticker(self):
    STARTED.append(self)
    return _START_TICKER(self)


def setUpModule():
    patcher = mock.patch.object(progress.Feed, 'start_ticker', _recorded_start_ticker)
    patcher.start()
    unittest.addModuleCleanup(patcher.stop)
    unittest.addModuleCleanup(stop_tickers)


def stop_tickers():
    while STARTED:
        feed = STARTED.pop()
        feed.stopped.set()
        thread = feed.thread
        if thread is not None:
            thread.join(10)


class TempFolder(tempfile.TemporaryDirectory):
    """A temporary folder whose removal first stops the feeds' tickers that write into it."""

    def cleanup(self):
        stop_tickers()
        super().cleanup()   # the with-statement's exit comes here too


class Clock:
    def __init__(self, now=1000.0):
        self.now = now

    def __call__(self):
        return self.now

    def go(self, seconds, feed=None):
        """Seconds pass, the feed's ticker once a second."""
        end = self.now + seconds
        while self.now < end:
            self.now = min(end, self.now + 1.0)
            if feed is not None:
                feed.tick()


def feed_in(folder, clock):
    return progress.Feed(Path(folder) / 'progress-1.json', log=lambda text: None, launch=False, clock=clock)


HOST_INFO = {'names': {'1': 'Ana', '2': 'Ben'}, 'players': 2, 'slot': 1}
ROWS_HOST = [{'slot': 1, 'ready': True, 'host': True}]
ROWS_BOTH = [{'slot': 1, 'ready': True, 'host': True}, {'slot': 2, 'ready': True}]


class TrackerTests(unittest.TestCase):
    def test_steps_only_forwards_and_the_bar_never_back(self):
        clock = Clock()
        t = progress.Tracker('restart_host', clock=clock, names={'2': 'Ben'}, players=2, own_slot=1)
        seen = [t.fraction()]
        for step, seconds in (('closing', 10), ('preparing', 30), ('closing', 5), ('x4', 20), ('players', 40),
                              ('loading', 200)):
            t.enter(step)
            for _ in range(int(seconds)):
                clock.now += 1
                seen.append(t.fraction())
        self.assertEqual(t.step, 'loading')                  # 'closing' again was ignored
        self.assertEqual(seen, sorted(seen))
        self.assertLess(seen[-1], 0.99)                       # time alone never fills the last step
        t.enter('back')
        self.assertEqual((t.state, t.fraction()), ('done', 1.0))
        self.assertTrue(all(state == 'in' for state in t.players.values()))

    def test_time_fills_a_step_only_up_to_its_next_real_event(self):
        clock = Clock()
        t = progress.Tracker('restart_join', clock=clock)
        t.enter('loading')
        clock.now += 1000
        stuck = t.fraction()
        t.floor('loading', 0.45, cap=0.72)                   # the first pass seen
        clock.now += 1000
        self.assertGreater(t.fraction(), stuck)
        before = sum(t.expected(s) for s in t.order[:t.current]) / sum(t.expected(s) for s in t.order)
        self.assertAlmostEqual(t.fraction(), before + (1 - before) * 0.72, places=3)

    def test_a_restart_shows_from_the_session_end_and_a_slow_step_says_so(self):
        clock = Clock()
        t = progress.Tracker('restart_host', clock=clock, players=2, own_slot=1)
        self.assertFalse(t.visible())                        # saving: X4 still runs the game
        t.enter('closing')
        self.assertTrue(t.visible())
        t.enter('preparing')
        snap = t.snapshot()
        self.assertEqual(snap['note'], '')
        self.assertEqual(snap['left'], progress.left_text(t.left_s()))
        clock.now += progress.STEPS['preparing'][1] * 2
        snap = t.snapshot()
        self.assertEqual(snap['note'], progress.STEPS['preparing'][2])
        self.assertEqual(snap['left'], 'Taking longer than usual')
        self.assertFalse(snap['hide_when_x4'])               # a restart stays (a banner) over X4's menu and load

    def test_a_first_game_steps_aside_while_x4_shows(self):
        t = progress.Tracker('host')
        self.assertTrue(t.visible())
        self.assertTrue(t.snapshot()['hide_when_x4'])

    def test_players_by_the_lobbys_rows_and_names(self):
        t = progress.Tracker('restart_host', names={'1': 'Ana', '2': 'Ben'}, players=3, own_slot=1)
        t.rows(ROWS_HOST, 3)
        names = {p['name']: p['state'] for p in t.snapshot()['players']}
        self.assertEqual(names, {'You (player 1, Ana)': 'you', 'Player 2 (Ben)': 'waiting', 'Player 3': 'waiting'})
        t.rows(ROWS_BOTH, 3)
        self.assertEqual(t.players, {1: 'you', 2: 'back', 3: 'waiting'})

    def test_a_failure_names_the_step_and_what_to_do(self):
        t = progress.Tracker('restart_join')
        t.enter('host_wait')
        t.fail(["The host's game did not open within 5 minutes.", 'Cancel to go back.'])
        snap = t.snapshot()
        self.assertEqual(snap['state'], 'failed')
        self.assertEqual(snap['failure']['lines'], ["The host's game did not open within 5 minutes."])
        self.assertIn("waiting for the host's continued game", snap['failure']['title'])
        self.assertIn('Continue a game', ' '.join(snap['failure']['help']))
        self.assertEqual([s['state'] for s in snap['steps']][:3], ['done', 'done', 'failed'])
        self.assertNotIn('left', snap)

    def test_left_text_is_rough_and_never_negative(self):
        self.assertEqual(progress.left_text(-5), 'Almost there')
        self.assertEqual(progress.left_text(44), 'About 40 seconds left')
        self.assertEqual(progress.left_text(60), 'About 60 seconds left')
        self.assertEqual(progress.left_text(100), 'About 1½ minutes left')
        self.assertEqual(progress.left_text(241), 'About 4 minutes left')


class FeedTests(unittest.TestCase):
    def setUp(self):
        self.tmp = TempFolder()
        self.clock = Clock()
        self.feed = feed_in(self.tmp.name, self.clock)

    def tearDown(self):
        self.tmp.cleanup()

    def written(self):
        return json.loads((Path(self.tmp.name) / 'progress-1.json').read_text(encoding='utf-8'))

    def test_the_hosts_restart_from_its_events(self):
        f, c = self.feed, self.clock
        f.rejoin('host', {'phase': 'saving'}, HOST_INFO)
        self.assertEqual((f.tracker.kind, f.tracker.step, self.written()['show']), ('restart_host', 'saving', False))
        c.go(10, f)
        f.rejoin('host', {'phase': 'restarting'}, HOST_INFO)
        self.assertTrue(self.written()['show'])
        f.event('x4_closed')
        c.go(20, f)
        progress.FEED, old = f, progress.FEED
        try:   # the next round asks CONTINUE itself: the same wait goes on
            progress.request('CONTINUE|0|5c1f7e277f53cf57|Friday|slot=1')
        finally:
            progress.FEED = old
        self.assertEqual(f.tracker.kind, 'restart_host')
        f.event('round', host=True)
        self.assertEqual(f.tracker.step, 'preparing')
        f.log_line('continue: desync-t12000 (-), tick 12000, 50.0 MB')
        f.log_line("missions: 3 in the save, owners 2,0,1 (0: nobody's)")
        self.assertAlmostEqual(f.tracker.floors['preparing'], 0.30)
        f.log_line('slot 2: ship 0000000000012345 (x in y), 2 ware(s) back')
        self.assertEqual(f.tracker.details['preparing'], "Giving every player's ship back")
        f.event('x4_started', pid=4242)
        self.assertEqual((f.tracker.step, self.written()['x4_pid']), ('x4', 4242))
        f.event('x4_menu')
        f.phase('hosting', ['Hosting'], {'players': ROWS_HOST})
        self.assertEqual(f.tracker.step, 'players')
        self.assertIn('Player 2 (Ben)', f.tracker.details['players'])
        f.phase('hosting', ['Hosting'], {'players': ROWS_BOTH})
        self.assertEqual(f.tracker.details['players'], 'Everyone is back.')
        f.phase('loading', ['Starting the game: you are player 1 of 2, the host.'], {'load_in': 29})
        c.go(10, f)
        self.assertEqual(f.tracker.details['loading'], 'Starting the game: every player loads the save together.')
        self.assertNotRegex(f.tracker.details['loading'], r'\d')    # 9 Dec: no long number before the load
        c.go(16.5, f)                                                  # 2.5 s left: the count
        self.assertEqual(f.tracker.details['loading'], '3')
        c.go(1, f)
        self.assertEqual(f.tracker.details['loading'], '2')
        c.go(1, f)
        self.assertEqual(f.tracker.details['loading'], '1')
        said = []
        f.log = said.append                                            # the load's moments in the launcher's log (11 Dec)
        f.client_line(1, "[Init   ] 0.00 Loading saved game 'save_009', first pass")
        f.client_line(1, '[X4LAN] NATIVE_GATE NAV_OCTREE_LOOKUP index=0 tick=0 site=75b0db')   # before the second pass
        f.client_line(1, "[Init   ] 3021.03 Loading saved game 'save_009', second pass")
        f.client_line(1, "[Init   ] 3021.03 Loading saved game 'save_009', second pass")   # said once
        f.client_line(1, '[X4LAN] NATIVE_GATE ANIM_SERVED_ROW index=8 tick=0 state=fb')
        f.client_line(1, '[X4LAN] NATIVE_GATE HUD_BOXES tick=1 armed=1')
        self.assertEqual(said, ["load: X4's first pass of the save begins", "load: X4's second pass of the save begins",
                                "load: this X4's first game step row (step 0): its load is done"])
        f.relay_line('NATIVE_GATE STALL slot=2 tick=0 waited_ms=1000')
        self.assertEqual(f.tracker.players[2], 'loading')
        c.go(5, f)
        written = self.written()
        self.assertEqual(written['detail'], 'Your game is loaded. Still loading: Player 2 (Ben).')
        self.assertEqual(written['left'], 'Waiting for 1 of 2 players to finish loading (0:05)')
        f.relay_line('NATIVE_GATE tick=0 failure=none done=False')
        f.client_line(1, '[X4LAN] NATIVE_GATE RENDER_MIDSTEP tick=5 armed=1')
        self.assertEqual(f.tracker.state, 'active')        # the first steps run ahead of the others: not yet
        f.relay_line('NATIVE_GATE tick=60 failure=none done=False')
        written = self.written()
        self.assertEqual((written['state'], written['fraction'], written['show']), ('done', 1.0, False))

    def test_a_joiners_restart_waits_for_the_host_then_joins(self):
        f = self.feed
        f.rejoin('join', {'phase': 'saving'}, {'slot': 2})
        f.rejoin('join', {'phase': 'restarting'}, {'slot': 2})
        f.event('round', host=False)
        f.phase('joining', ['Looking up ABCD-EFGH...'], {})
        self.assertEqual(f.tracker.step, 'host_wait')
        f.phase('joining', ['Restarting after the desync: waiting for the host to open the continued game...'], {})
        self.assertEqual(f.tracker.step, 'host_wait')
        f.phase('joining', ['Joining the game...'], {})
        self.assertEqual(f.tracker.step, 'joining')
        f.phase('preparing', ['Downloading the session from the master server (190 MB)...'],
                {'progress': {'what': 'download', 'done': 0.5}})
        self.assertAlmostEqual(f.tracker.floors['joining'], 0.45)
        f.event('x4_started', pid=7)
        f.phase('waiting', ['Joined'], {'players': ROWS_BOTH, 'slot': 2})
        self.assertEqual(f.tracker.players, {1: 'back', 2: 'you'})
        self.assertIn('host', f.tracker.name(1))
        f.phase('loading', [], {'load_in': 25})
        f.client_line(2, "[Init   ] 3021.03 Loading saved game 'save_009', second pass")
        f.client_line(2, '[X4LAN] NATIVE_GATE REGION_CAMERA tick=60 mode=view')
        self.assertEqual(f.tracker.state, 'done')

    def test_a_joiners_restart_says_when_it_waits_for_the_hosts_save(self):
        """Row 88: the continued game is open, its save not uploaded yet (netjoin.master_join): the window says that, in the
        step the wait is at, not 'Joining the game' with nothing moving."""
        f = self.feed
        f.rejoin('join', {'phase': 'restarting'}, {'slot': 2})
        f.event('round', host=False)
        f.phase('joining', ['Restarting after the desync: waiting for the host to open the continued game...'], {})
        f.phase('joining', ['Joining the game...'], {})
        self.assertEqual(f.tracker.step, 'joining')
        line = "Waiting for the host's save: the host is still uploading the game..."
        f.phase('joining', [line, 'Asking again every 5 s, for at most 10 more minutes. Cancel stops waiting.'], {})
        self.assertEqual((f.tracker.step, f.tracker.details['joining']), ('joining', line))
        g = feed_in(self.tmp.name, self.clock)   # the wait before the join's first try: the host_wait step says it
        g.rejoin('join', {'phase': 'restarting'}, {'slot': 2})
        g.event('round', host=False)
        g.phase('joining', [line], {})
        self.assertEqual((g.tracker.step, g.tracker.details['host_wait']), ('host_wait', line))

    def test_no_restart_shows_nothing(self):
        f = self.feed
        f.rejoin('host', {'phase': 'saving'}, HOST_INFO)
        f.rejoin('host', {'phase': 'failed', 'text': 'Out of sync. The game was not restarted.'}, HOST_INFO)
        self.assertEqual(f.tracker.state, 'closed')
        self.assertFalse(self.written()['show'])
        f.rejoin('host', {'phase': 'flagged', 'text': 'No automatic restart'}, HOST_INFO)
        self.assertEqual(f.tracker.state, 'closed')

    def test_a_failed_round_and_a_stopped_launcher(self):
        f = self.feed
        f.rejoin('join', {'phase': 'restarting'}, {'slot': 2})
        f.event('round')
        f.phase('error', ["The host's game did not open within 5 minutes.", 'Cancel to go back.'], {})
        self.assertEqual(self.written()['state'], 'failed')
        self.assertTrue(self.written()['show'])
        g = feed_in(self.tmp.name, self.clock)
        g.rejoin('host', {'phase': 'restarting'}, HOST_INFO)
        g.end({'ended': 'X4 was closed in the menu'})
        self.assertEqual(g.tracker.failure['lines'], ['The launcher stopped: X4 was closed in the menu.'])

    def test_a_first_games_wait_closes_on_the_page_quietly(self):
        f = self.feed
        f.begin('host')
        f.phase('preparing', ['Getting the session ready...'], {'progress': {'what': 'session', 'done': 0.3}})
        self.assertAlmostEqual(f.tracker.floors['preparing'], 0.3)
        f.phase('idle', ['Multiplayer'], {})               # cancelled on the page
        self.assertEqual(f.tracker.state, 'closed')
        f.begin('join')
        f.end({'ended': 'X4 was closed in the menu'})       # the player closed X4: no failure for a first game
        self.assertEqual(f.tracker.state, 'closed')

    def test_a_restart_replaces_a_first_games_wait_but_not_the_other_way(self):
        f = self.feed
        f.begin('host')
        f.rejoin('host', {'phase': 'saving'}, HOST_INFO)
        self.assertEqual(f.tracker.kind, 'restart_host')
        f.begin('join')
        self.assertEqual(f.tracker.kind, 'restart_host')

    def test_hooks_are_quiet_without_a_feed_and_never_raise(self):
        old = progress.FEED
        progress.FEED = None
        try:
            progress.event('x4_started', pid=1)
            progress.rejoin('host', {'phase': 'saving'})
            progress.request('HOST|0|2|x')
            self.assertFalse(progress.showing())
            broken = mock.Mock()
            broken.event.side_effect = RuntimeError('boom')
            progress.FEED = broken
            progress.event('round')                         # logged, not raised
            broken.log.assert_called()
        finally:
            progress.FEED = old


THREE = {'names': {'1': 'Ana', '2': 'Ben', '3': 'Cy'}, 'players': 3, 'slot': 1}
ROWS_THREE = [{'slot': 1, 'ready': True, 'host': True}, {'slot': 2, 'ready': True}, {'slot': 3, 'ready': True}]


class LoadWaitTests(unittest.TestCase):
    """14 Dec (load99-1): a continued 72 MB game of three players whose load waited 3 min 18 s for one PC after the
    host's own load was done (the relay then went on without it). The bar must not claim the end while a third of the
    wait is still ahead, must say whom it waits for with a counter, and the next load must expect what this one took."""

    def setUp(self):
        self.tmp = TempFolder()
        self.clock = Clock()
        self.feed = feed_in(self.tmp.name, self.clock)

    def tearDown(self):
        self.tmp.cleanup()

    def written(self):
        return json.loads((Path(self.tmp.name) / 'progress-1.json').read_text(encoding='utf-8'))

    def to_the_load(self, f, c):
        """Continue: the session prepared (72 MB), the players in, the common load and this PC's two passes."""
        progress.FEED, old = f, progress.FEED
        try:
            progress.request('CONTINUE|0|5c1f7e277f53cf57|Friday|slot=1')
        finally:
            progress.FEED = old
        f.tracker.names, f.tracker.own_slot = {1: 'Ana', 2: 'Ben', 3: 'Cy'}, 1
        f.phase('preparing', ['Preparing the game'], {})
        f.log_line('continue: desync-t22440 (-), tick 22440, 73.4 MB')
        c.go(60, f)
        f.phase('hosting', ['Hosting'], {'slot': 1, 'players': ROWS_THREE})
        c.go(20, f)
        f.phase('loading', ['Starting the game'], {'load_in': 5})
        c.go(18, f)
        f.client_line(1, "[Init   ] 0.00 Loading saved game 'save_009', first pass")
        c.go(10, f)
        f.client_line(1, "[Init   ] 3021.03 Loading saved game 'save_009', second pass")
        c.go(45, f)

    def test_the_expected_load_grows_with_the_save_and_the_players(self):
        t = progress.Tracker('continue', players=2, own_slot=1)
        self.assertEqual(t.expected('loading'), progress.STEPS['loading'][1])
        t.save_mb = 73.4
        self.assertAlmostEqual(t.expected('loading'), 105 * 73.4 / 47.0, places=3)
        t = progress.Tracker('continue', players=3, own_slot=1, save_mb=73.4)
        self.assertAlmostEqual(t.expected('loading'), 105 * 73.4 / 47.0 * 1.15, places=3)
        self.assertEqual(t.expected('players'), progress.STEPS['players'][1])   # people, not the save

    def test_a_load_three_times_as_long_as_expected_never_claims_the_end(self):
        f, c = self.feed, self.clock
        self.to_the_load(f, c)
        f.relay_line('NATIVE_GATE STALL slot=2 tick=0 waited_ms=1014 at=x')
        f.relay_line('NATIVE_GATE STALL slot=3 tick=0 waited_ms=1014 at=x')
        start, expected = f.tracker.started, f.tracker.expected('loading')
        seen = []
        for _ in range(int(3 * expected)):   # the others load three times as long as this PC's whole load step
            c.go(1, f)
            seen.append((c.now, self.written()))
        end = c.now + 60                     # the game runs a minute later still
        for now, snap in seen:
            self.assertLess(snap['fraction'], 0.99)
            if end - now >= (end - start) / 3:
                self.assertLess(snap['fraction'], 0.90, now - start)   # a third of the real time ahead: headroom
        snap = seen[-1][1]
        self.assertEqual(snap['detail'], 'Your game is loaded. Still loading: Player 2 (Ben), Player 3 (Cy).')
        self.assertRegex(snap['left'], r'^Waiting for 2 of 3 players to finish loading \(\d+:\d\d\)$')
        self.assertIn('are still loading the save', snap['note'])
        self.assertNotIn('Almost there', [s['left'] for _, s in seen])
        self.assertNotIn('stuck', snap)                                 # another PC's load: not this PC stuck
        counters = {s['left'] for _, s in seen}
        self.assertGreater(len(counters), 100)                         # the counter moves: a sign of life
        self.assertEqual([s['fraction'] for _, s in seen], sorted(s['fraction'] for _, s in seen))

    def test_three_players_one_late(self):
        f, c = self.feed, self.clock
        self.to_the_load(f, c)
        f.relay_line('NATIVE_GATE STALL slot=2 tick=0 waited_ms=1014 at=x')
        f.relay_line('NATIVE_GATE STALL slot=3 tick=0 waited_ms=1014 at=x')
        c.go(30, f)
        two = self.written()['fraction']
        f.relay_line('NATIVE_GATE STALL_END slot=2 tick=0 at=x')
        c.go(15, f)
        snap = self.written()
        self.assertGreater(snap['fraction'], two)
        self.assertEqual(snap['left'], 'Waiting for 1 of 3 players to finish loading (0:45)')
        self.assertEqual(snap['detail'], 'Your game is loaded. Still loading: Player 3 (Cy).')
        self.assertEqual({p['name']: p['state'] for p in snap['players']},
                         {'You (player 1, Ana)': 'you', 'Player 2 (Ben)': 'loaded', 'Player 3 (Cy)': 'loading'})
        f.relay_line('NATIVE_GATE DROP slot=3 tick=0 waited_ms=200005 remaining=1,2 at=x why=load')
        snap = self.written()
        self.assertEqual(snap['detail'], 'The game starts without Player 3 (Cy): their load did not finish in time.')
        f.relay_line('NATIVE_GATE tick=60 failure=none done=False')
        self.assertEqual(self.written()['state'], 'done')

    def test_two_late_players_written_one_after_the_other_and_the_host_itself_late(self):
        """The relay writes a STALL row per late player: the first alone must not make this PC loaded when the next row
        names it (the host itself was among the late ones in four loads of 14 Dec)."""
        f, c = self.feed, self.clock
        self.to_the_load(f, c)
        f.relay_line('NATIVE_GATE STALL slot=2 tick=0 waited_ms=1000 at=x')
        f.relay_line('NATIVE_GATE STALL slot=1 tick=0 waited_ms=1000 at=x')
        c.go(10, f)
        snap = self.written()
        self.assertFalse(f.tracker.own_loaded())
        self.assertNotIn('Waiting for', snap['left'])
        self.assertLess(snap['fraction'], (sum(f.tracker.expected(s) for s in f.tracker.order[:3])
                                           + progress.OWN_LOADED * f.tracker.expected('loading'))
                        / sum(f.tracker.expected(s) for s in f.tracker.order))

    def test_a_joiner_hears_who_still_loads_from_the_hosts_board(self):
        t = progress.Tracker('join', players=3, own_slot=2, names={'3': 'Cy'})
        t.enter('loading')
        t.board([{'slot': 1, 'you': False, 'state': 'ready'}, {'slot': 2, 'you': True, 'state': 'loading'},
                 {'slot': 3, 'you': False, 'state': 'loading'}])
        self.assertFalse(t.own_loaded())                               # its own load not done: no word on the others
        t.board([{'slot': 1, 'you': False, 'state': 'ready'}, {'slot': 2, 'you': True, 'state': 'ready'},
                 {'slot': 3, 'you': False, 'state': 'silent'}])
        snap = t.snapshot()
        self.assertEqual(snap['left'], 'Waiting for 1 of 3 players to finish loading (0:00)')
        self.assertEqual(snap['detail'], 'Your game is loaded. Still loading: Player 3 (Cy).')

    def test_the_second_load_of_the_same_save_expects_what_the_first_took(self):
        f, c = self.feed, self.clock
        self.to_the_load(f, c)
        f.relay_line('NATIVE_GATE STALL slot=3 tick=0 waited_ms=1000 at=x')
        c.go(150, f)
        took = c.now - f.tracker.entered['loading']
        f.relay_line('NATIVE_GATE STALL_END slot=3 tick=0 at=x')
        f.relay_line('NATIVE_GATE tick=60 failure=none done=False')
        self.assertEqual(f.tracker.state, 'done')
        c.go(600)
        f.begin('continue', THREE)
        self.assertAlmostEqual(f.tracker.expected('loading'), took, delta=1.0)
        self.assertEqual(f.tracker.save_mb, 73.4)                       # the session's save, before its row comes again
        other = feed_in(self.tmp.name, c)                               # the launcher started again: from its file
        other.begin('continue', THREE)
        self.assertAlmostEqual(other.tracker.expected('loading'), took, delta=1.0)
        other.tracker.save_mb = 73.4 * 2                                # a save twice as large: twice as long
        self.assertAlmostEqual(other.tracker.expected('loading'), 2 * took, delta=2.0)


class LogFormatTests(unittest.TestCase):
    """The lines the feed reads are the launcher's and X4's own (their formats in the source)."""

    def test_the_continued_sessions_lines_are_still_written_so(self):
        text = (ROOT / 'src/lockstep/launcher/milestone.py').read_text(encoding='utf-8')
        for needle in ('log(f"continue: ', 'log(f"missions: ', "log(f'player references: ", 'log(f"one player: ',
                       'log(f"slot {key}: ship ', 'log(f"continued session '):
            self.assertIn(needle, text)

    def test_the_relays_rows(self):
        self.assertTrue(progress.RELAY_TICK.match('NATIVE_GATE tick=61 failure=none done=False'))
        self.assertTrue(progress.RELAY_STALL.search('NATIVE_GATE STALL slot=2 tick=0 waited_ms=1011 at=x'))


class SimulationTests(unittest.TestCase):
    def test_every_scenario_of_the_simulated_restart(self):
        import restart_progress_sim as sim
        with TempFolder() as tmp, mock.patch.object(sim.progresswin, 'render', return_value=(1, 1, b'\0\0\0\0')), \
                mock.patch.object(sim.progresswin, 'write_png'):
            results = {}
            for name, (script, info) in sim.SCENARIOS.items():
                stages, feed = sim.play(name, script, info, Path(tmp))
                sim.check(name, stages)
                results[name] = feed.tracker.state
        self.assertEqual(results, {'host-restart': 'done', 'join-restart': 'done', 'slow-load': 'active',
                                   'host-gone': 'failed', 'launcher-stops': 'failed', 'first-host': 'active',
                                   'first-join': 'active', 'first-launch': 'done', 'launch-stuck': 'active',
                                   'launch-no-steam': 'failed', 'launch-x4-exits': 'failed', 'launch-own-x4': 'failed',
                                   'back-to-page': 'done', 'host-handover': 'active', 'host-stuck': 'active'})
        # the window that never waits without a word: the stuck scenarios end saying so
        with TempFolder() as tmp:
            for name in ('launch-stuck', 'host-stuck'):
                stages, feed = sim.play(name, *sim.SCENARIOS[name], Path(tmp), pictures=False)
                self.assertTrue(feed.snapshot().get('stuck'), name)


class WindowDecisionTests(unittest.TestCase):
    """progresswin.App.decide with Windows' answers replaced: when the window shows, as a banner, or closes."""

    def app(self, snap, owner_alive=True, x4=None):
        app = progresswin.App.__new__(progresswin.App)
        app.snap, app.missing_since, app.screen, app.failed_at, app.owner = snap, None, None, None, 99
        app.clock = Clock()
        patches = [mock.patch.object(progresswin, 'process_window', return_value=x4),
                   mock.patch.object(progresswin, 'process_alive', return_value=owner_alive),
                   mock.patch.object(progresswin, 'monitor_rects', return_value=None),
                   mock.patch.object(progresswin, 'user32', mock.Mock())]
        for p in patches:
            p.start()
            self.addCleanup(p.stop)
        return app

    def snap(self, **fields):
        t = progress.Tracker(fields.pop('kind', 'restart_host'), players=2, own_slot=1)
        t.enter(fields.pop('step', 'preparing'))
        out = t.snapshot()
        out.update(fields)
        return out

    def test_large_without_x4_banner_with_it_gone_when_done(self):
        self.assertEqual(self.app(self.snap()).decide(), (True, False, False))
        self.assertEqual(self.app(self.snap(), x4=123).decide(), (True, True, False))
        self.assertEqual(self.app(self.snap(state='done')).decide(), (False, False, True))
        self.assertEqual(self.app(self.snap(state='closed')).decide(), (False, False, True))

    def test_a_first_games_wait_steps_aside_for_x4(self):
        self.assertEqual(self.app(self.snap(kind='host'), x4=123).decide(), (False, False, False))
        self.assertEqual(self.app(self.snap(kind='host')).decide(), (True, False, False))

    def test_the_launcher_gone(self):
        app = self.app(self.snap(), owner_alive=False)
        self.assertEqual(app.decide(), (True, False, False))
        self.assertEqual(app.snap['state'], 'failed')
        self.assertIn('stopped', app.snap['failure']['title'])
        # with X4 up the game may run: the window never stays over it
        self.assertEqual(self.app(self.snap(), owner_alive=False, x4=123).decide(), (False, False, True))

    def test_a_failure_is_shown_for_a_while(self):
        app = self.app(self.snap(state='failed', keep_s=60))
        self.assertEqual(app.decide()[0], True)
        app.clock.now += 61
        self.assertEqual(app.decide(), (False, False, True))

    def test_texts(self):
        self.assertEqual(progresswin.percent(0.625), '62 %')
        self.assertEqual(progresswin.status_line({'left': 'About 2 minutes left', 'elapsed': '1 min 05 s'}),
                         'About 2 minutes left  ·  1 min 05 s so far')
        self.assertEqual(progresswin.short_title({'restart': True}), 'Out of sync: the game is restarting for everyone')
        self.assertEqual(progresswin.rgb(0x112233), 0x332211)


@unittest.skipUnless(sys.platform == 'win32', 'GDI drawing')
class DrawingTests(unittest.TestCase):
    def test_every_step_draws_as_a_window_and_a_banner(self):
        clock = Clock()
        for kind in progress.KINDS:
            t = progress.Tracker(kind, clock=clock, names={'2': 'Ben'}, players=2, own_slot=1)
            for step in t.order[:-1]:
                t.enter(step, 'detail')
                for compact in (False, True):
                    width, height, pixels = progresswin.render(t.snapshot(), 1.25, compact)
                    self.assertEqual(len(pixels), width * height * 4)
                    self.assertGreater(height, 60)
            t.fail(['why'])
            progresswin.render(t.snapshot(), 1.0, False)

    def test_polished_bar_cards_and_resync_strip_render_across_scales(self):
        clock = Clock()
        t = progress.Tracker('restart_host', clock=clock, names={'1': 'Ana', '2': 'Ben'}, players=2, own_slot=1)
        t.enter('preparing', 'Placing every player where they were')
        t.floor('preparing', 0.65)
        snap = dict(t.snapshot(), version='0.27.2.4', resync='Resync: preparing (42 s since the Resync).',
                    log=r'C:\Users\test\helper.log')
        for scale in (1.0, 1.25, 1.5):
            for compact in (False, True):
                w, h, px = progresswin.render(snap, scale, compact, anim=7)
                self.assertEqual(len(px), w * h * 4)
                self.assertGreater(h, 60)

    def test_png(self):
        with TempFolder() as tmp:
            path = Path(tmp) / 'a.png'
            progresswin.write_png(path, 2, 1, bytes([0, 0, 255, 0, 255, 0, 0, 0]))
            data = path.read_bytes()
            self.assertTrue(data.startswith(b'\x89PNG\r\n\x1a\n'))
            import zlib
            idat = data[data.index(b'IDAT') + 4:]
            self.assertEqual(zlib.decompress(idat[:idat.index(b'IEND') - 8]), bytes([0, 255, 0, 0, 0, 0, 255]))


class LauncherHookTests(unittest.TestCase):
    """netlobby's hooks reach the feed."""

    def test_the_restart_watch_tells_the_feed(self):
        calls = []
        stub = mock.Mock()
        stub.rejoin.side_effect = lambda *args: calls.append(args)
        flow = mock.Mock()
        start = mock.Mock(slot=1, host_slot=1, arm_at=0, open_slots=(), overlay=None)
        with mock.patch.object(progress, 'FEED', stub), TempFolder() as tmp:
            watch = netlobby.rejoin_watch(flow, start, None, Path(tmp), lambda text: None, {'players': 2})
            watch.show('saving', rejoin.TEXT['saving'], True)
        self.assertEqual(calls[0][0], 'host')
        self.assertEqual(calls[0][1]['phase'], 'saving')
        flow.state.stick.assert_called()

    def test_run_ends_an_unfinished_wait_with_why(self):
        stub = mock.Mock()
        with mock.patch.object(progress, 'FEED', stub), \
                mock.patch.object(netlobby, 'run_once', return_value={'outcome': 'closed', 'ended': 'X4 was closed'}):
            netlobby.run(mock.Mock(player_closes=False), lambda text: None)
        stub.end.assert_called_once()
        self.assertEqual(stub.end.call_args[0][0]['ended'], 'X4 was closed')
        stub.event.assert_not_called()


if __name__ == '__main__':
    unittest.main()
